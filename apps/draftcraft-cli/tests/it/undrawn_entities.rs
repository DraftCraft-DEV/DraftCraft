//! `convert` to an image says how many model-space entities it can't draw, by type, instead of
//! leaving them out silently (#1208). The exit code stays 0.

use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_draftcraft-cli")).args(args).output().unwrap()
}

/// A line, two foreign REGIONs and a DWF underlay: the last three are kept as unknown entities
/// (PDF underlays are drawn; DWF ones are not available yet).
const PROXIES: &str = "0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\n0\n10\n0\n20\n0\n11\n5\n21\n5\n\
0\nREGION\n8\n0\n70\n1\n1\nabc\n\
0\nREGION\n8\n0\n70\n1\n1\ndef\n\
0\nDWFUNDERLAY\n8\n0\n10\n0\n20\n0\n41\n1\n42\n1\n43\n1\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn convert_to_an_image_warns_about_entities_it_cannot_draw() {
    let dir = std::env::temp_dir().join(format!("cc-cli-undrawn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("proxies.dxf");
    std::fs::write(&input, PROXIES).unwrap();
    let input = input.to_str().unwrap();

    let out = cli(&["info", input]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["counts"]["Proxy"], 3, "{v}");

    for ext in ["svg", "png", "pdf"] {
        let image = dir.join(format!("out.{ext}"));
        let out = cli(&["convert", input, image.to_str().unwrap()]);
        assert!(out.status.success(), "{:?}: {}", out.status, String::from_utf8_lossy(&out.stderr));
        let err = String::from_utf8_lossy(&out.stderr);
        let warnings: Vec<&str> = err.lines().filter(|l| l.contains("not drawn")).collect();
        assert_eq!(warnings.len(), 1, "{ext}: {err}");
        assert_eq!(warnings[0], format!("{input}: 3 entities not drawn (DWFUNDERLAY: 1, REGION: 2)"), "{ext}");
    }

    // A DXF copy keeps them, so there is nothing to warn about.
    let copy = dir.join("copy.dxf");
    let out = cli(&["convert", input, copy.to_str().unwrap()]);
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("not drawn"), "{}", String::from_utf8_lossy(&out.stderr));

    // A drawing without them: no warning.
    let sample = dir.join("sample.dxf");
    assert!(cli(&["sample", "floorplan", sample.to_str().unwrap()]).status.success());
    let out = cli(&["convert", sample.to_str().unwrap(), dir.join("sample.svg").to_str().unwrap()]);
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("not drawn"), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An object of another application that saved a picture of itself (proxy graphics: here one
/// line) is drawn from it, so converting to an image doesn't warn about it.
#[test]
fn a_proxy_with_graphics_is_drawn_without_a_warning() {
    let mut chunk = 2u32.to_le_bytes().to_vec();
    for v in [0.0f64, 0.0, 0.0, 10.0, 5.0, 0.0] {
        chunk.extend(v.to_le_bytes());
    }
    let mut g = ((8 + 8 + chunk.len()) as u32).to_le_bytes().to_vec();
    g.extend(1u32.to_le_bytes());
    g.extend(((8 + chunk.len()) as u32).to_le_bytes());
    g.extend(6u32.to_le_bytes());
    g.extend(chunk);
    let hex: String = g.iter().map(|b| format!("{b:02X}")).collect();
    let dxf = format!(
        "0\nSECTION\n2\nENTITIES\n0\nACAD_PROXY_ENTITY\n5\nAB\n100\nAcDbEntity\n8\n0\n100\nAcDbProxyEntity\n90\n498\n91\n500\n92\n{}\n310\n{hex}\n93\n0\n94\n0\n95\n33\n70\n0\n0\nENDSEC\n0\nEOF\n",
        g.len()
    );
    let dir = std::env::temp_dir().join(format!("cc-cli-proxy-drawn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("proxy.dxf");
    std::fs::write(&input, dxf).unwrap();
    let out = cli(&["info", input.to_str().unwrap()]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["counts"]["Proxy"], 1, "{v}");
    let out = cli(&["convert", input.to_str().unwrap(), dir.join("out.svg").to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("not drawn"), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}
