# Security Policy

## Reporting a vulnerability

Please do **not** report security vulnerabilities through public GitHub issues, discussions or pull requests.

Use GitHub's private vulnerability reporting if it is available for this repository:

1. Open the **Security** tab of the repository.
2. Select **Report a vulnerability** (or **Security advisories**).
3. Provide a clear description, affected component, reproduction steps and any relevant proof of concept.

If private reporting is unavailable, contact the repository owner privately through an existing trusted channel. Do not open a public issue.

Reports will be reviewed privately. Please allow reasonable time for investigation and remediation before any public disclosure.

## Scope

Security is a foundational property of InTouch. Areas of particular sensitivity include:

- Identity, key generation, key rotation and recovery
- End-to-end encryption and MLS group state
- Invitation and capability-link validation
- Authorization boundaries between Spaces and channels
- Relay, discovery and peer-connection handling
- Local storage encryption and device authorization
- Sensitive data handling in telemetry and diagnostics

## Expectations

- Do not access, modify or exfiltrate data that does not belong to you.
- Do not disrupt services or degrade availability while testing.
- Use test accounts and synthetic data wherever possible.
- Keep findings confidential until a coordinated fix is available.

## Attribution

Made with love from OneOrigin.
