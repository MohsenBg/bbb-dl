use std::path::Path;
use std::{fs, io};

pub fn download_to_file(url: &str, path: &Path, skip_if_exists: bool) -> Result<u64, String> {
    if skip_if_exists && path.is_file() {
        println!("Skipping {} (already exists)", path.display());
        return Ok(0);
    }

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create directory: {e}"))?;
    }

    println!("Downloading {} ...", path.display());

    let response = ureq::get(url)
        .call()
        .map_err(|e| format!("request failed: {e}"))?;

    let mut reader = response.into_body().into_reader();

    let mut file = fs::File::create(path).map_err(|e| format!("failed to create file: {e}"))?;

    let bytes =
        io::copy(&mut reader, &mut file).map_err(|e| format!("failed to write file: {e}"))?;

    Ok(bytes)
}
