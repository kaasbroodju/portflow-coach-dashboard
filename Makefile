# The dashboard in Rust (spec 085). The Python app does not need this file.
CARGO := cargo
MANIFEST := --manifest-path rust/Cargo.toml

.DEFAULT_GOAL := help
.PHONY: help teacher student test check format

help: ## Show this list
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-10s %s\n", $$1, $$2}'

# On NixOS, run these inside `nix-shell`; `check` and `format` need `nix-shell --arg lints true`.
# On Ubuntu they need: libfontconfig-dev libwayland-dev libxkbcommon-x11-dev
teacher: ## Start the dashboard for coaches and guild masters
	$(CARGO) run $(MANIFEST) -p dashboard-teacher

student: ## Start the dashboard for students
	$(CARGO) run $(MANIFEST) -p dashboard-student

test: ## Run all tests, without a screen
	env -u DISPLAY -u WAYLAND_DISPLAY $(CARGO) test $(MANIFEST) --workspace --locked

check: ## Check formatting and lints, and run all tests
	$(CARGO) fmt $(MANIFEST) --all --check
	$(CARGO) clippy $(MANIFEST) --workspace --all-targets --locked -- -D warnings
	$(MAKE) --no-print-directory test

format: ## Format the Rust code
	$(CARGO) fmt $(MANIFEST) --all
