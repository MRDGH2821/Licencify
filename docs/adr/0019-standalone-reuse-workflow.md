# Licencify targets REUSE 3.3 as a standalone tool

Licencify will support the full REUSE 3.3 compliance workflow by default, including per-file licensing and compliance checks. It will implement the workflow without requiring the separate REUSE tool or Python, so users can continue to use the standalone CLI. The REUSE specification is the compliance
target; the REUSE tool is a compatibility reference. Proprietary notices remain supported through a custom `LicenseRef-Proprietary` identifier.
