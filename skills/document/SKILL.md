---
name: document
description: Maintain canonical product guidance, examples, migration instructions and release notes.
---

# Document

Check supported behavior, contracts, configuration and usage against both intent and implementation. Resolve discrepancies before presenting a claim as supported. An accidental defect cannot define the contract.

Write in English for the product's users and maintainers. Organize focused pages by responsibility. In a monorepo, each application or package owns its guidance. Keep shared context and cross-application contracts at the root. Link to the authoritative page and preserve ownership and evidence when consolidating material.

Update affected examples, references and terminology. Check links, headings and formatting against project conventions. Omit placeholders, generic tutorials and development history. Keep internal plans, task names, review discussions and execution details in Harness work records.

## Release notes

Distinguish available behavior from unreleased changes. Maintain an accessible record for each published version in the project's established release history or publication channel. Add a separate changelog or per-version site only when readers need it.

Cover relevant capabilities, fixes, compatibility, deprecations and required upgrade actions. Explain migration or rollback limits. Check generated notes against released changes, preserve useful history and link to canonical guidance. Use [Git release guidance](../git/references/releases.md) for version choice, source tags and publication checks.
