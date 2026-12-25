use crate::{boundary::real_path, lifecycle::Grant};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
};
use url::Url;

pub fn root(g: &Grant) -> Result<String> {
    g.check()?;
    Url::from_directory_path(g.boundary.path())
        .map(|url| url.into())
        .map_err(|_| Fault::InvalidPath)
}
fn allowed(path: &str) -> Result<()> {
    relative(path, false)?;
    if path.split('/').any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err(Fault::Denied);
    }
    Ok(())
}
pub fn file(g: &Grant, path: &str) -> Result<String> {
    g.check()?;
    allowed(path)?;
    let actual = real_path(&g.boundary.file(path)?)?;
    Url::from_file_path(actual)
        .map(|url| url.into())
        .map_err(|_| Fault::InvalidPath)
}
pub fn resolve(g: &Grant, raw: &str) -> Result<String> {
    g.check()?;
    if raw.len() > 16384 {
        return Err(Fault::Limit);
    }
    let uri = Url::parse(raw).map_err(|_| Fault::InvalidPath)?;
    if uri.scheme() != "file"
        || uri.host().is_some()
        || uri.query().is_some()
        || uri.fragment().is_some()
    {
        return Err(Fault::Denied);
    }
    let path = uri.to_file_path().map_err(|_| Fault::InvalidPath)?;
    let root = g.boundary.path();
    let relative = path
        .strip_prefix(&root)
        .ok()
        .and_then(|p| p.to_str())
        .ok_or(Fault::Denied)?;
    allowed(relative)?;
    let actual = real_path(&g.boundary.file(relative)?)?;
    if actual != path {
        return Err(Fault::Denied);
    }
    Ok(relative.into())
}
