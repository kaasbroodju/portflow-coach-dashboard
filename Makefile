# The dashboard in Rust (spec 085). The Python app does not need this file.
CARGO := cargo
MANIFEST := --manifest-path rust/Cargo.toml

.DEFAULT_GOAL := help
.PHONY: help teacher student shortcut test check format

help: ## Show this list
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-10s %s\n", $$1, $$2}'

# On NixOS, run these inside `nix-shell`; `check` and `format` need `nix-shell --arg lints true`.
# On Ubuntu they need: libfontconfig-dev libwayland-dev libxkbcommon-x11-dev
teacher: ## Start the dashboard for coaches and guild masters
	$(CARGO) run $(MANIFEST) -p dashboard-teacher

student: ## Start the dashboard for students
	$(CARGO) run $(MANIFEST) -p dashboard-student

SHARE := $(or $(XDG_DATA_HOME),$(HOME)/.local/share)
shortcut: ## Put the dashboard with its logo in the menu of Linux, for this user
	$(CARGO) build $(MANIFEST) -p dashboard-teacher
	install -Dm644 rust/common/ui/assets/icon.png "$(SHARE)/icons/hicolor/192x192/apps/portflow-coach-dashboard.png"
	install -d "$(SHARE)/applications"
	sed 's|@PROGRAM@|$(CURDIR)/rust/target/debug/dashboard-teacher|' rust/dashboard-teacher/linux/portflow-coach-dashboard.desktop > "$(SHARE)/applications/portflow-coach-dashboard.desktop"

test: ## Run all tests, without a screen
	env -u DISPLAY -u WAYLAND_DISPLAY $(CARGO) test $(MANIFEST) --workspace --locked

check: ## Check formatting and lints, and run all tests
	$(CARGO) fmt $(MANIFEST) --all --check
	$(CARGO) clippy $(MANIFEST) --workspace --all-targets --locked -- -D warnings
	$(MAKE) --no-print-directory test

format: ## Format the Rust code
	$(CARGO) fmt $(MANIFEST) --all
