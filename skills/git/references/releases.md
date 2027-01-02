# Versioning and releases

## Project convention

Identify the release unit, whether application, package, service or coordinated components. Preserve an established convention suited to the ecosystem and consumers. Prefer [Semantic Versioning](https://semver.org/) for compatibility or document a better fit such as [calendar versioning](https://calver.org/). Keep package, build and deployment identifiers distinct and traceable.

Use existing tooling and [product documentation](../../document/SKILL.md) to maintain the release unit, policy, publication destinations, required checks and installation or activation requirements.

## Version choice

Assess compatibility against actual public APIs, commands, configuration and persisted formats. Commit labels provide clues. Under stable SemVer, increment major for incompatibility, minor for compatible functionality or deprecation, and patch for compatible fixes.

Document pre-1.0 increments, instability and migration needs. Identify prereleases and channels clearly. Preserve published contents. Corrections to released code or artifacts require a new version.

Update the version source, dependent manifests and generated metadata with established tools. Verify agreement before publication and preserve independently versioned components.

## Source and release identity

Create [annotated tags](https://git-scm.com/docs/git-tag) for new releases using established naming and signing rules. Verify the remote tag points to the exact validated commit. Check publishing or rebuilding cannot silently select another revision. Trace artifacts or deployments to that source through immutable identifiers.

Publish an accessible release record with [notes](../../document/SKILL.md#release-notes), source and artifact or deployment links. Prefer the native release surface, such as [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). Otherwise use versioned history or distribution metadata with equivalent traceability. Verify the tag and record independently.

## Publication and completion

Honor existing authority for integration, publication, deployment and installation. Install an unmerged revision only on the user's explicit request. Prepare the reviewable release and checks up to any remaining approval boundary. Reuse suitable native mechanisms and automation.

Verify the published version, notes, required artifacts and distribution references. Complete authorized deployment and local activation where required. Check the version actually available to consumers. Report pending destinations or actions with reasons and next steps.

On resumption, inspect existing publication and complete only missing steps. Preserve published tags and contents. Reconstruct missing notes from released source and evidence, with accurate dates and verification claims. Retain release history and artifacts still in use during [cleanup](../../clean/SKILL.md).
