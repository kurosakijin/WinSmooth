use super::*;

#[test]
fn addresses_and_boundaries() {
    let s = Server::parse("sftp://me@[::1]:2202/folder A/").unwrap();
    assert_eq!((&*s.host, s.port, &*s.path), ("::1",2202,"/folder A"));
    assert_eq!(Server::parse("sftp://example").unwrap().path, ".");
    assert_eq!(Server::parse("ftp://example").unwrap().port, 21);
    for url in ["sftp://a:b@example", "ftp://x/../bad", "ftp://host/ok\r\nDELE", "sftp://", "ftp://x:0"] {
        assert!(Server::parse(url).is_err(),"{url}");
    }
    for bad in ["", "..", "a\\b", "a:b", "NUL.txt", "LPT2", "com¹.dat", "x?", "x\r", "a."] {
        assert!(!valid(bad),"{bad}");
    }
    let p = Progress::default();
    assert!(p.copy(&mut &b"abc"[..],&mut Vec::new(),Some(4)).is_err());
    p.cancel.store(true,Relaxed);
    assert!(p.copy(&mut &b"abc"[..],&mut Vec::new(),None).is_err());
}

#[test]
#[ignore = "Requires explicitly provisioned loopback FTP and SFTP fixtures"]
fn loopback_roundtrip() -> Result<()> {
    let root = std::env::temp_dir().join(format!("winsmooth-test-{}", unique()));
    fs::create_dir(&root)?;
    let expected = (0..320_000).map(|i| (i % 239) as u8).collect::<Vec<_>>();
    for scheme in ["ftp","sftp"] {
        let port = std::env::var(format!("WS_{}_PORT",scheme.to_uppercase()))?;
        let server = Server::parse(&format!("{scheme}://127.0.0.1:{port}/"))?;
        let creds = || Login { user:"test".into(),pass:Zeroizing::new(std::env::var("WS_TEST_PASS").unwrap()) };
        if server.ssh { assert!(Remote::connect(&server,creds(),|_|false).is_err()); }
        let (mut client,path) = Remote::connect(&server,creds(),|fp| fp == std::env::var("WS_TEST_FP").unwrap())?;
        assert!(client.list(&path)?.iter().any(|r| r.dir && r.name == "folder"));
        let path = join(&path,"folder");
        let local = root.join(format!("space {scheme}.dat"));
        fs::write(&local,&expected)?;
        let progress = Progress::default();
        client.upload(&path,&local,&progress)?;
        assert!(client.upload(&path,&local,&progress).is_err());
        let list = client.list(&path)?;
        let row = list.iter().find(|row| row.name == local.file_name().unwrap().to_str().unwrap()).ok_or("Missing uploaded file")?;
        assert!(client.download(&path,row,&root,&progress).is_err());
        fs::remove_file(&local)?;
        client.download(&path,row,&root,&progress)?;
        assert_eq!(fs::read(&local)?,expected);
        fs::remove_file(local)?;
        println!("{scheme} round trip passed");
    }
    fs::remove_dir(root)?;
    Ok(())
}
