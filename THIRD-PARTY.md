# Components supplied with Sable

## Windows

- The Windows package includes the upstream [Servo 0.9.0 desktop build and source](https://github.com/servo/servo/releases/tag/v0.9.0). Its files include the compressed license inventory at `servo/resources/resource_protocol/license.html.gz`. The [matching source tree](https://github.com/servo/servo/tree/v0.9.0) is available under the terms in that distribution, including [MPL 2.0](https://www.mozilla.org/MPL/2.0/). Sable starts the upstream executable as a separate process. The optional `sable-dark.css` file belongs to Sable.
- [Microsoft.Web.WebView2 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47) supplies the x64 loader. The Microsoft notice is in `Microsoft-WebView2.txt`. The browser runtime is installed separately.
- [webview2-rs](https://github.com/wravery/webview2-rs/tree/edc2caf886175ccaebe86078c9cfe1ae2a187328) supplies the Rust bindings. See `webview2-rs.txt`.
- `Cargo.lock` records the Rust dependency versions. The Windows archive includes package names, license identifiers and available upstream notices in `notices/Rust-packages.txt`. The asn1-rs-impl crate uses the license files from [asn1-rs](https://github.com/rusticata/asn1-rs).

## Android

The camera scanner uses [ZXing Core 3.5.3](https://github.com/zxing/zxing/tree/zxing-3.5.3) by the ZXing authors under the Apache License, Version 2.0. See `Apache-2.0.txt`. Web pages render in the device's system WebView.

The source tree keeps the individual license files under `third-party`. The Windows archive keeps them under `notices`.
