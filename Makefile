# Enter the project toolchain once, preserving Make flags and user overrides.
TARGETS := sdk run test-world survival build release pack install-pack test test-module test-integration test-game test-multiplayer test-visual clippy install-mutants mutants mutants-all check smoke verify setup runtime native prepare client
.PHONY: help sync doctor $(TARGETS)
.NOTPARALLEL:
help:
	@echo 'make doctor | sync | $(TARGETS)'

doctor sync:
	@python3 scripts/toolchain.py $@

ifndef CIVILIZATION_TOOLS
.PHONY: bootstrap
$(TARGETS): bootstrap
	@:
bootstrap:
	@python3 scripts/toolchain.py run $(MAKE) $(filter $(TARGETS),$(MAKECMDGOALS))
else
# The SDK and launcher own compilation. Make only selects a profile and inputs.
VERSIONS ?= $(HOME)/Library/Application Support/horizon-launcher/versions
SDK_BUILD := $(shell sed -n 's/^horizon = "\([0-9a-f]*\)"/\1/p' horizon-mod.toml)
PIN := $(shell echo "$(SDK_BUILD)" | cut -c1-7)
BASE ?= $(shell cd "$(VERSIONS)" 2>/dev/null && ls -d nightly-*-$(PIN) 2>/dev/null | tail -1)
GAME := $(shell sed -n 's/^game = "\([^"]*\)"/\1/p' horizon-mod.toml)
RESOURCES ?= $(VERSIONS)/$(BASE)/.local/horizon-client/$(GAME)
GAME_ID := $(subst .,,$(GAME))
INSTANCE := civilization-$(GAME_ID)
WORLD ?= Civilization-Dev
GAME_DIR ?= $(CURDIR)/.horizon/dev/$(GAME)/base
# Reuse the launcher's complete, pinned API + runtime when available.
PREBUILT := $(VERSIONS)/../native/prebuilt/$(SDK_BUILD)-$(shell rustc -vV | sed -n 's/^host: //p')
ifeq ($(shell test -f "$(PREBUILT)/api.stamp" && test -f "$(PREBUILT)/runtime.stamp" && echo yes),yes)
export HORIZON_PREBUILT_SDK ?= $(PREBUILT)
endif
MODE = --creative
ARGS = --resources "$(RESOURCES)" --world "$(WORLD)" --game-dir "$(GAME_DIR)" --home "$(GAME_DIR)" $(MODE) $(GAME_ARGS)
MODS := target/dev/standalone
PACKAGE := target/dev/package
CONTROL := $(VERSIONS)/$(BASE)/horizon-ctl
NATIVE_CLIENT := $(CURDIR)/target/horizon-mod/native/$(shell echo "$(SDK_BUILD)" | cut -c1-12)/run/horizon-client
VISUAL_PYTHON ?= uv run --isolated --python 3.12 --with pillow==12.2.0 python
MUTANTS_VERSION := 27.1.0
MUTANTS_JOBS ?= 3

client:
	@if test -z "$(BASE)"; then python3 scripts/toolchain.py client "$(VERSIONS)"; fi

prepare: client
	horizon-launcher prepare --version "$(BASE)"

runtime: $(if $(filter file,$(origin RESOURCES)),client)
	@if test ! -f "$(RESOURCES)/horizon-resources.json" && test "$(origin RESOURCES)" = file; then horizon-launcher prepare --version "$(BASE)"; fi
	@test -f "$(RESOURCES)/horizon-resources.json" || { echo 'Set RESOURCES to prepared Horizon resources (see docs/develop.md)'; exit 1; }
	@mkdir -p "$(GAME_DIR)"

run: runtime
	cargo horizon-mod run -- $(ARGS)

test-world: WORLD := Test-$(shell date +%Y%m%d-%H%M%S)
test-world: runtime
	python3 scripts/flat_world.py "$(RESOURCES)" "$(GAME_DIR)" "$(WORLD)" $(filter --game-tests,$(GAME_ARGS))
	cargo horizon-mod run -- $(ARGS)

build: sdk
	cargo fetch --locked
	python3 scripts/native_stage.py "$(PACKAGE)"
	@mkdir -p "$(PACKAGE)/.horizon/sdk" target/horizon-mod
	@rsync -a --delete .horizon/sdk/ "$(PACKAGE)/.horizon/sdk/"
	cd "$(PACKAGE)" && cargo horizon-mod build
	cp "$(PACKAGE)/target/horizon-mod/civilization.hmod" target/horizon-mod/

# Local single-mod candidate. No upload, credentials, or change to a player profile.
release: check test build
	python3 scripts/release.py

pack: build
	python3 scripts/modpack.py

install-pack: client build
	python3 scripts/modpack.py --install

sdk: ;

test: sdk
	cargo test --locked

test-module: sdk
	cargo test --locked --lib module_tests::

test-integration: sdk
	cargo test --locked --lib integration_tests::

test-game: sdk $(if $(filter --list,$(GAME_TEST)),,client)
	python3 scripts/game_tests.py "$(CONTROL)" "$(GAME_TEST)"

test-multiplayer: sdk client
	python3 scripts/multiplayer_tests.py "$(CONTROL)" "$(NATIVE_CLIENT)" "$(RESOURCES)"

test-visual: sdk client
	$(VISUAL_PYTHON) scripts/visual_tests.py "$(CONTROL)" "$(SCENE)"

clippy: sdk
	cargo clippy --locked --all-targets -- -D warnings

install-mutants:
	cargo install --locked --version $(MUTANTS_VERSION) cargo-mutants

# Copy only build inputs. The ignored .horizon directory contains both the
# required SDK and local game saves, which must stay out of worker copies.
mutants: MUTANTS_CONFIG := --config "$(CURDIR)/scripts/mutants.conf"
mutants mutants-all: sdk
	@cargo mutants --version >/dev/null 2>&1 || { echo 'Run make install-mutants first'; exit 1; }
	@set -eu; \
	tree=$$(mktemp -d); trap 'rm -rf "$$tree"' EXIT; \
	cp -R Cargo.toml Cargo.lock horizon-mod.toml src assets data "$$tree/"; \
	mkdir "$$tree/.horizon"; ln -s "$(CURDIR)/.horizon/sdk" "$$tree/.horizon/sdk"; \
	CARGO_PROFILE_TEST_DEBUG=0 cargo mutants --dir "$$tree" $(MUTANTS_CONFIG) \
	    --output "$(CURDIR)/target/$@" --jobs $(MUTANTS_JOBS) \
	    --cargo-arg=--locked --cargo-arg=--lib --minimum-test-timeout 10 $(MUTANTS_ARGS)

check:
	cargo horizon-mod check

setup:
	@horizon-launcher instance list --json | python3 -c 'import json,sys; sys.exit(not any(i["id"]=="$(INSTANCE)" for i in json.load(sys.stdin)))' || horizon-launcher instance create "Civilization $(GAME_ID)"
	$(MAKE) native TRUST=--trust-native-code

VERSION = python3 scripts/native_version.py "$(INSTANCE)" "$(VERSIONS)" "$(SDK_BUILD)"
native: sdk client
	cargo fetch --locked
	python3 scripts/native_stage.py "$(MODS)/civilization"
	horizon-launcher native-build "$(CURDIR)/$(MODS)" --instance $(INSTANCE) --version "$(BASE)" $(TRUST)

	@$(VERSION)

survival: MODE =
survival: WORLD = Civilization-Survival
survival: GAME_DIR = $(shell horizon-launcher instance list --json | python3 -c 'import json,sys; print(next(i["home"] for i in json.load(sys.stdin) if i["id"]=="$(INSTANCE)"))')
survival: runtime native
	@build=$$($(VERSION)) && "$(VERSIONS)/$$build/horizon-client" $(ARGS)

smoke: client
	python3 -u scripts/smoke.py "$(CONTROL)"

verify: check clippy test test-game test-multiplayer test-visual pack smoke
endif
