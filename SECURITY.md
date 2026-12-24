# Security Policy

## Reporting a Vulnerability

Please open a private security advisory on GitHub (**Security → Advisories → Report a vulnerability**) or open an issue without disclosing sensitive local credentials or system details.

## Security Design

- Zero third-party Rust crates (minimal supply-chain surface).
- Strictly user-mode operation: never modifies Windows `System32`, registry display drivers, kernel drivers, or Secure Boot.
- Official Mesa3D binaries are downloaded over HTTPS directly from `github.com/pal1000/mesa-dist-win`.
