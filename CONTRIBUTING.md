# Contributing to esplender 4.2.23 LTS

Thank you for contributing! We keep `esplender` **tiny, zero-dependency, fast, and safe**.

## Guidelines

1. **Zero external crates** by default — prefer Rust `std` and direct Win32 FFI.
2. **Never commit binaries** (`*.exe`, `*.dll`, `*.blend`, `*.msi`, `runtime/`, `target/`).
3. **Never touch `C:\Windows\System32`**, kernel drivers, Secure Boot, or user global environment variables.
4. **No hardcoded paths** (`C:\HDD\...`, usernames, etc.).
5. **Run checks before opening a PR:**

```powershell
cargo test --release
cargo build --release
.\target\release\esplender.exe --probe
```

## Reporting Benchmarks

When opening a PR affecting optimization or backends, please include your CPU, GPU, RAM, Windows version, and output of `esplender.exe --bench-compare`.
