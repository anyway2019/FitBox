use crate::{write_new_file, Formula, FormulaError, IntervalTemplate};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PresetError {
    #[error("Cannot read or save preset: {0}")]
    Io(#[from] io::Error),
    #[error("Invalid preset, unsupported version or file larger than 64 KiB")]
    Invalid,
    #[error(transparent)]
    Formula(#[from] FormulaError),
    #[error("Invalid workout name, duration, repeat count or target range")]
    Workout,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldFile {
    version: u8,
    fields: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkoutFile {
    version: u8,
    template: IntervalTemplate,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T, PresetError> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(PresetError::Invalid);
    }
    serde_json::from_slice(&bytes).map_err(|_| PresetError::Invalid)
}

fn encode(value: impl Serialize) -> Result<Vec<u8>, PresetError> {
    let bytes = serde_json::to_vec_pretty(&value).map_err(|_| PresetError::Invalid)?;
    if bytes.len() > LIMIT {
        return Err(PresetError::Invalid);
    }
    Ok(bytes)
}

fn parse_fields(file: FieldFile) -> Result<Vec<Formula>, PresetError> {
    if file.version != 1 {
        return Err(PresetError::Invalid);
    }
    let mut fields = Vec::new();
    for text in file.fields {
        text.parse::<Formula>()?.add_to(&mut fields)?;
    }
    Ok(fields)
}

fn field_bytes(fields: &[Formula]) -> Result<Vec<u8>, PresetError> {
    let mut checked = Vec::new();
    let mut texts = Vec::new();
    for field in fields {
        field.clone().add_to(&mut checked)?;
        let unit = if field.unit().is_empty() {
            String::new()
        } else {
            format!("[{}]", field.unit())
        };
        texts.push(format!("{}{unit}={}", field.id(), field.expression()));
    }
    encode(FieldFile {
        version: 1,
        fields: texts,
    })
}

pub fn load_fields(path: &Path) -> Result<Vec<Formula>, PresetError> {
    let fields = parse_fields(read(path)?)?;
    if fields.is_empty() {
        return Err(PresetError::Invalid);
    }
    Ok(fields)
}

pub fn save_fields(path: &Path, fields: &[Formula]) -> Result<(), PresetError> {
    if fields.is_empty() {
        return Err(PresetError::Invalid);
    }
    Ok(write_new_file(path, &field_bytes(fields)?)?)
}

fn default_path(library: &Path) -> PathBuf {
    let mut file = library.as_os_str().to_owned();
    file.push(".fields.json");
    file.into()
}

pub fn load_default_fields(library: &Path) -> Result<Vec<Formula>, PresetError> {
    match read(&default_path(library)) {
        Err(PresetError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        result => parse_fields(result?),
    }
}

/// Only the app-owned default may be replaced. Empty disables auto-apply.
/// Preserve unrelated, corrupt or newer settings for recovery.
pub fn save_default_fields(library: &Path, fields: &[Formula]) -> Result<(), PresetError> {
    let bytes = field_bytes(fields)?;
    let path = default_path(library);
    load_default_fields(library)?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

fn valid_range(low: Option<f64>, high: Option<f64>, max: f64) -> bool {
    match (low, high) {
        (None, None) => true,
        (Some(a), Some(b)) => (0.0..=max).contains(&a) && (a..=max).contains(&b) && b > 0.,
        _ => false,
    }
}

fn validate(t: &IntervalTemplate) -> Result<(), PresetError> {
    let label = |s: &str| {
        !s.trim().is_empty() && s.chars().count() <= 48 && !s.chars().any(char::is_control)
    };
    if !label(&t.id)
        || !label(&t.name)
        || t.description.len() > 1024
        || !(1..=64).contains(&t.steps.len())
        || t.steps.iter().any(|s| {
            !label(&s.name)
                || !(1.0..=86400.0).contains(&s.duration_s)
                || !(1..=100).contains(&s.repeat)
                || !valid_range(s.target_power_low, s.target_power_high, 10.)
                || !valid_range(s.target_hr_low, s.target_hr_high, 1.)
                || (s.target_power_low.is_none() && s.target_hr_low.is_none())
                || s.cadence.is_some_and(|v| !(1.0..=300.).contains(&v))
        })
    {
        return Err(PresetError::Workout);
    }
    Ok(())
}

pub fn load_workout(path: &Path) -> Result<IntervalTemplate, PresetError> {
    let file: WorkoutFile = read(path)?;
    if file.version != 1 {
        return Err(PresetError::Invalid);
    }
    validate(&file.template)?;
    Ok(file.template)
}

pub fn save_workout(path: &Path, template: &IntervalTemplate) -> Result<(), PresetError> {
    validate(template)?;
    let bytes = encode(WorkoutFile {
        version: 1,
        template: template.clone(),
    })?;
    Ok(write_new_file(path, &bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_fields_and_opt_in_defaults_roundtrip_independently() {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("test.json");
        let path = dir.path().join("fields.json");
        let fields = vec![
            "v[km/h]=speed*3.6".parse().unwrap(),
            "extra=dev(0,1)".parse().unwrap(),
        ];
        save_fields(&path, &fields).unwrap();
        assert!(save_fields(&path, &fields).is_err());
        let loaded = load_fields(&path).unwrap();
        assert_eq!(loaded[0].unit(), "km/h");
        assert_eq!(loaded[1].expression(), "dev(0,1)");
        assert!(load_default_fields(&library).unwrap().is_empty());
        save_default_fields(&library, &loaded).unwrap();
        assert_eq!(load_default_fields(&library).unwrap().len(), 2);
        save_default_fields(&library, &[]).unwrap();
        assert!(load_default_fields(&library).unwrap().is_empty());
        assert!(!library.exists());
    }

    #[test]
    fn invalid_or_newer_presets_are_never_executed_or_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("test.json");
        let path = default_path(&library);
        for text in [
            r#"{"version":1,"fields":["a=1","a=2"]}"#,
            r#"{"version":2,"fields":["v=speed"]}"#,
            r#"{"version":1,"fields":["a=1","b=eval(2)"]}"#,
            &" ".repeat(LIMIT + 1),
        ] {
            fs::write(&path, text).unwrap();
            assert!(load_fields(&path).is_err());
            assert!(save_default_fields(&library, &[]).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }

    #[test]
    fn plans_require_consistent_targets_and_bounded_steps() {
        let dir = tempfile::tempdir().unwrap();
        for mut template in crate::builtin_templates() {
            let path = dir.path().join(&template.id);
            save_workout(&path, &template).unwrap();
            assert_eq!(load_workout(&path).unwrap(), template);
            assert!(save_workout(&path, &template).is_err());
            template.steps[0].target_hr_high = None;
            assert!(validate(&template).is_err());
            template.steps[0].target_hr_low = None;
            assert!(validate(&template).is_ok());
            template.steps[0].repeat = 0;
            assert!(validate(&template).is_err());
            template.steps.clear();
            assert!(validate(&template).is_err());
        }
    }
}
