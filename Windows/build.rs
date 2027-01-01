use std::{env, fs, path::PathBuf, process::Command};

fn icon() -> Vec<u8> {
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut payload = Vec::<u8>::new();
    let start = 6 + 16 * sizes.len();
    for n in sizes {
        let at = payload.len();
        let stride = n.div_ceil(32) * 4;
        let mut mask = vec![0u8; stride * n];
        for value in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            payload.extend_from_slice(&(value as u32).to_le_bytes());
        }
        for j in 0..n {
            for i in 0..n {
                let mut sum = [0u32; 4];
                for v in 0..4 {
                    for u in 0..4 {
                        let x = (i as f32 + (u as f32 + 0.5) / 4.) * 100. / n as f32 - 50.;
                        let y = 50. - (j as f32 + (v as f32 + 0.5) / 4.) * 100. / n as f32;
                        if (x.abs() - 27.).max(0.).hypot((y.abs() - 27.).max(0.)) > 22. {
                            continue;
                        }
                        let rgb = if (x - 18.).abs().sqrt() + (y + 13.).abs().sqrt() < 3.75 {
                            [0xf0, 0xd4, 0xa3]
                        } else if (x + 2.).hypot(y - 1.) < 35. && (x - 9.).hypot(y + 9.) > 30. {
                            [0x98, 0xe2, 0xc0]
                        } else {
                            [0x10, 0x1b, 0x18]
                        };
                        sum[0] += rgb[2];
                        sum[1] += rgb[1];
                        sum[2] += rgb[0];
                        sum[3] += 1;
                    }
                }
                if sum[3] == 0 {
                    mask[j * stride + i / 8] |= 128 >> (i % 8);
                }
                for c in 0..3 {
                    payload.push((sum[c] / sum[3].max(1)) as u8);
                }
                payload.push(((sum[3] * 255 + 8) / 16) as u8);
            }
        }
        payload.extend(mask);
        out.extend_from_slice(&[n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&((payload.len() - at) as u32).to_le_bytes());
        out.extend_from_slice(&((start + at) as u32).to_le_bytes());
    }
    out.extend(payload);
    out
}
fn main() {
    println!("cargo:rerun-if-changed=assets/sable.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("sable.ico"), icon()).unwrap();
    fs::copy("assets/sable.manifest", dir.join("sable.manifest")).unwrap();
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    // VERSIONINFO needs four integers. Preserve the full SemVer text for
    // Explorer while giving Canvas builds a numeric file revision.
    let (core, build) = version.split_once("+canvas.").unwrap_or((&version, "0"));
    let revision = build
        .split_once(".flow.")
        .map_or(build, |(canvas, _)| canvas)
        .parse::<u16>()
        .expect("Canvas revision must fit VERSIONINFO");
    let numeric = format!("{},{revision}", core.replace('.', ","));
    fs::write(
        dir.join("sable.rc"),
        r#"
101 ICON "sable.ico"
1 24 "sable.manifest"
1 VERSIONINFO
FILEVERSION @NUMBERS@
PRODUCTVERSION @NUMBERS@
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription","Sable Canvas Browser\0"
      VALUE "ProductName","Sable Canvas\0"
      VALUE "FileVersion","@VERSION@\0"
      VALUE "ProductVersion","@VERSION@\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        .replace("@NUMBERS@", &numeric)
        .replace("@VERSION@", &version),
    )
    .unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let (exe, args, file) = if msvc {
        (
            "rc.exe",
            vec!["/nologo", "/fosable.res", "sable.rc"],
            "sable.res",
        )
    } else {
        (
            "windres.exe",
            vec!["sable.rc", "-O", "coff", "sable.o"],
            "sable.o",
        )
    };
    let status = Command::new(exe)
        .current_dir(&dir)
        .args(args)
        .status()
        .expect("Missing Windows resource compiler");
    assert!(status.success(), "Resource build failed");
    println!("cargo:rustc-link-arg-bins={}", dir.join(file).display());
}
