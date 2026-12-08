# @databento/dbn

[![build](https://github.com/databento/dbn/actions/workflows/build.yaml/badge.svg)](https://github.com/databento/dbn/actions/workflows/build.yaml)
![node](https://img.shields.io/badge/node-22.22+-blue.svg)
![license](https://img.shields.io/github/license/databento/dbn?color=blue)

Node.js bindings for the `dbn` Rust library, used by the `databento` Node.js client library.
For more information about the encoding, read our [introduction to DBN](https://databento.com/docs/standards-and-conventions/databento-binary-encoding).

Using this library is for advanced users and is not fully documented or supported.

## Installation

```sh
npm install @databento/dbn
```

Prebuilt binaries are installed as optional dependencies for macOS (arm64 and x64),
Linux (arm64 and x64, glibc and musl) and Windows (x64).

## Usage and documentation

See the [documentation](https://databento.com/docs) for the Databento client libraries.

## Building

`@databento/dbn` is written in Rust, so you'll need to have [Rust installed](https://www.rust-lang.org/)
as well as Node.js 22.22 or later.

To build and test, run the following commands:
```sh
git clone https://github.com/databento/dbn
cd dbn/js
npm ci
npm run build
npm test
```

## License

Distributed under the [Apache 2.0 License](https://www.apache.org/licenses/LICENSE-2.0.html).
