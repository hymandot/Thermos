use crate::engineering::{
    Conditions, EnergySettings, Invalid, Layer, analyze, annual_energy, savings, validate_name,
};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

const SCHEMA_VERSION: u32 = 1;
const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ALTERNATIVES: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub name: String,
    pub layers: Vec<Layer>,
    pub installed_cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    pub conditions: Conditions,
    pub layers: Vec<Layer>,
    pub energy: EnergySettings,
    pub alternatives: Vec<Alternative>,
}

#[derive(Deserialize)]
struct Version {
    schema_version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFile {
    schema_version: u32,
    project: Project,
}

#[derive(Serialize)]
struct ProjectFileRef<'a> {
    schema_version: u32,
    project: &'a Project,
}

impl Project {
    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name("Project name", &self.name)?;
        let baseline = annual_energy(&analyze(&self.conditions, &self.layers)?, &self.energy)?;
        if self.alternatives.len() > MAX_ALTERNATIVES {
            return Err(Invalid(format!(
                "A project supports up to {MAX_ALTERNATIVES} alternatives."
            )));
        }
        for (index, alternative) in self.alternatives.iter().enumerate() {
            (|| {
                validate_name("Alternative name", &alternative.name)?;
                let scenario_energy = annual_energy(
                    &analyze(&self.conditions, &alternative.layers)?,
                    &self.energy,
                )?;
                savings(baseline, scenario_energy, alternative.installed_cost)?;
                Ok::<_, Invalid>(())
            })()
            .map_err(|error| Invalid(format!("Alternative {}: {error}", index + 1)))?;
        }
        Ok(())
    }
}

pub fn decode(bytes: &[u8]) -> Result<Project, Invalid> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(Invalid("Project file exceeds 2 MiB.".into()));
    }
    let version: Version = serde_json::from_slice(bytes)
        .map_err(|error| Invalid(format!("Invalid project JSON: {error}")))?;
    if version.schema_version != SCHEMA_VERSION {
        return Err(Invalid(format!(
            "Unsupported project version {}. This release reads version {SCHEMA_VERSION}.",
            version.schema_version
        )));
    }
    let file: ProjectFile = serde_json::from_slice(bytes)
        .map_err(|error| Invalid(format!("Invalid project JSON: {error}")))?;
    debug_assert_eq!(file.schema_version, SCHEMA_VERSION);
    file.project.validate()?;
    Ok(file.project)
}

pub fn encode(project: &Project) -> Result<Vec<u8>, Invalid> {
    project.validate()?;
    let mut bytes = serde_json::to_vec_pretty(&ProjectFileRef {
        schema_version: SCHEMA_VERSION,
        project,
    })
    .map_err(|error| Invalid(format!("Project serialization failed: {error}")))?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FILE_BYTES {
        return Err(Invalid("Project file exceeds 2 MiB.".into()));
    }
    Ok(bytes)
}

pub fn load(path: &Path) -> Result<Project, Invalid> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| {
            file.take((MAX_FILE_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
        })
        .map_err(|error| Invalid(format!("Could not read {}: {error}", path.display())))?;
    decode(&bytes)
}

pub fn write_file(path: &Path, bytes: &[u8], overwrite: bool) -> Result<(), Invalid> {
    let result = (|| {
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
        let mut writer = BufWriter::new(temporary.as_file_mut());
        writer.write_all(bytes)?;
        writer.flush()?;
        drop(writer);
        temporary.as_file().sync_all()?;
        if overwrite {
            temporary.persist(path)?;
        } else {
            temporary.persist_noclobber(path)?;
        }
        Ok::<(), std::io::Error>(())
    })();
    result.map_err(|error| Invalid(format!("Could not write {}: {error}", path.display())))
}

pub const REGRESSION: &[u8] = include_bytes!("../examples/regression-wall.json");
pub const WINTER_WALL: &[u8] = include_bytes!("../examples/winter-retrofit.json");
pub const REVERSED: &[u8] = include_bytes!("../examples/inward-heat-gain.json");
