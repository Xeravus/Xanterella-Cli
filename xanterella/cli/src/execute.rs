use prolyxena::engine::lexer::vfs::*;
use xanterella_core::{
    Xanterella,
    prolyxena::{ExtractError, Nixtractor},
    xanterella::{Device, RealCommandRunner},
};

use crate::get_flake;

pub async fn execute_extract(flake: Option<&str>) -> Result<(), ExtractError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let flake = get_flake(flake, &config);

    let mut prolyxena1 = FsData::new(&flake);

    let mut prolyxena2 = FsData::new(&flake);

    let mut prolyxena3 = FsData::new(&flake);

    let mut prolyxena4 = FsData::new(&flake);

    let mut prolyxena5 = FsData::new(&flake);

    if let Err(e) = prolyxena1.load() {
        eprintln!("Extraction-Error: '{}'", e)
    }

    if let Err(e) = prolyxena2.load() {
        eprintln!("Extraction-Error: '{}'", e)
    }

    if let Err(e) = prolyxena3.load() {
        eprintln!("Extraction-Error: '{}'", e)
    }

    if let Err(e) = prolyxena4.load() {
        eprintln!("Extraction-Error: '{}'", e)
    }

    if let Err(e) = prolyxena5.load() {
        eprintln!("Extraction-Error: '{}'", e)
    }

    let extractor1 = Nixtractor::new(&mut prolyxena1);

    let extractor2 = Nixtractor::new(&mut prolyxena2);

    let extractor3 = Nixtractor::new(&mut prolyxena3);

    let extractor4 = Nixtractor::new(&mut prolyxena4);

    let extractor5 = Nixtractor::new(&mut prolyxena5);

    match extractor1.await.extract_hosts().await {
        Ok(_) => println!("Hosts OK"),
        Err(e) => return Err(e),
    };

    match extractor2.await.extract_profiles().await {
        Ok(_) => println!("Profiles OK"),
        Err(e) => return Err(e),
    };

    match extractor3.await.extract_modules().await {
        Ok(_) => println!("Modules OK"),
        Err(e) => return Err(e),
    };

    match extractor4.await.extract_templates().await {
        Ok(_) => println!("Templates OK"),
        Err(e) => return Err(e),
    };

    match extractor5.await.extract_packages().await {
        Ok(_) => println!("Packages OK"),
        Err(e) => return Err(e),
    };

    Ok(())
}
