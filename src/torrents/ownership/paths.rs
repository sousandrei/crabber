use std::path::Path;

use super::{Error, Job};
use crate::torrents::settings::Mapping;

#[derive(Clone, Default)]
pub(in crate::torrents) struct Roots(Option<Mapping>);

fn root(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
}

impl Roots {
    pub fn new(mapping: Option<Mapping>) -> Result<Self, Error> {
        if let Some(paths) = &mapping {
            let remote = paths.remote.as_bytes();
            let absolute = paths.remote.starts_with('/')
                || paths.remote.starts_with("\\\\")
                || matches!(remote, [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic());
            if !absolute
                || !Path::new(&paths.local).is_absolute()
                || [&paths.local, &paths.remote].iter().any(|path| {
                    path.contains(char::is_control)
                        || path.split(['/', '\\']).any(|s| matches!(s, "." | ".."))
                })
            {
                return Err(qbittorrent::Error::InvalidDestination.into());
            }
        }
        Ok(Self(mapping))
    }

    pub fn remote<'a>(&'a self, local: &'a str) -> Result<&'a str, Error> {
        match &self.0 {
            None => Ok(local),
            Some(paths) if Path::new(local) == Path::new(&paths.local) => Ok(&paths.remote),
            Some(_) => Err(Error::UnsafeOutput),
        }
    }

    // Only translate exact destinations that Crabber could have generated.
    // Remote paths stay unchanged for client checks and database writes.
    pub fn local(&self, job: &Job) -> Result<Job, Error> {
        let Some(paths) = &self.0 else {
            return Ok(job.clone());
        };
        let remote = root(&paths.remote);
        let folder = ["movies", "shows"]
            .into_iter()
            .find(|name| job.completed == format!("{remote}/{name}"))
            .ok_or(Error::UnsafeOutput)?;
        if uuid::Uuid::parse_str(&job.id).is_err()
            || job.incomplete != format!("{remote}/incomplete/{}", job.id)
        {
            return Err(Error::UnsafeOutput);
        }

        let local = root(&paths.local);
        Ok(Job {
            completed: format!("{local}/{folder}"),
            incomplete: format!("{local}/incomplete/{}", job.id),
            ..job.clone()
        })
    }
}
