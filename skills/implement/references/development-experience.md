# Development experience

Assess the existing application and changed prerequisites. Fit the project's tooling and keep verification proportional. Report anything that could not be exercised.

## Preparation and startup

Aim for one development command that prepares dependencies, configuration, generated assets and required services, then starts the application predictably. Diagnose missing prerequisites before changing them. Preparation should be idempotent and preserve user data and configuration.

Start project-managed services through established tooling. For external services, validate configuration, access and availability. Check actual readiness before reporting success.

Exercise the affected path from a representative initial state. Check that repeated preparation and restarts preserve configuration and data. When a prerequisite is missing or unavailable, check that diagnostics identify the failure and next useful action.

## Status and diagnostics

Use concise English phrases and a small, consistent set of state indicators. Summarize routine operations and retain access to raw diagnostics. Support redirected output without depending on color. Never announce readiness after a failed command.

## Local and remote CI

Document a local verification command. Have remote CI run the same project checks on the project's platform with aligned tool versions, configuration and service prerequisites. Check formatting, lint, applicable types and tests without rewriting sources.

Use maintained idiomatic formatter and linter presets with minimal customization. Preserve established conventions and choose readable, consistent defaults for new projects. Check unused variables and deprecated APIs where supported. Require zero lint warnings and resolve diagnostics without suppressing them to pass.
