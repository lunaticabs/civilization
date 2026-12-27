# The SDK and launcher own compilation. Make only selects a profile and inputs.
VERSIONS ?= $(HOME)/Library/Application Support/horizon-launcher/versions
SDK_BUILD := $(shell sed -n 's/^horizon = "\([0-9a-f]*\)"/\1/p' horizon-mod.toml)
PIN := $(shell echo "$(SDK_BUILD)" | cut -c1-7)
BASE ?= $(shell cd "$(VERSIONS)" 2>/dev/null && ls -d nightly-*-$(PIN) 2>/dev/null | tail -1)
GAME := $(shell sed -n 's/^game = "\([^"]*\)"/\1/p' horizon-mod.toml)
RESOURCES ?= $(VERSIONS)/$(BASE)/.local/horizon-client/$(GAME)
INSTANCE := civilization-2641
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

.PHONY: sdk help run survival build release pack install-pack test check smoke verify setup runtime native prepare
.NOTPARALLEL:
help:
	@echo 'make prepare | setup | survival | run | build | release | pack | install-pack | test | check | smoke | verify'

prepare:
	horizon-launcher prepare --version "$(BASE)"

runtime:
	@test -f "$(RESOURCES)/horizon-resources.json" || { echo 'Set RESOURCES to prepared Horizon resources (see docs/develop.md)'; exit 1; }
	@mkdir -p "$(GAME_DIR)"

run: runtime
	cargo horizon-mod run -- $(ARGS)

build:
	cargo horizon-mod build

# Local single-mod candidate. No upload, credentials, or change to a player profile.
release: check test build
	python3 scripts/release.py

pack: build
	python3 scripts/modpack.py

install-pack: build
	python3 scripts/modpack.py --install

sdk:
	@test -f .horizon/sdk/build && grep -q "$$(cat .horizon/sdk/build)" horizon-mod.toml || cargo horizon-mod check

test: sdk
	RUSTFLAGS="$(RUSTFLAGS) --cfg horizon_testing" cargo test --features horizon-mod-api/testing

check:
	cargo horizon-mod check

setup:
	@horizon-launcher instance list --json | python3 -c 'import json,sys; sys.exit(not any(i["id"]=="$(INSTANCE)" for i in json.load(sys.stdin)))' || horizon-launcher instance create "Civilization 2641"
	$(MAKE) native TRUST=--trust-native-code

VERSION = python3 scripts/native_version.py "$(INSTANCE)" "$(VERSIONS)" "$(SDK_BUILD)"
native:
	@mkdir -p "$(MODS)/civilization"
	rsync -a --delete Cargo.toml Cargo.lock horizon-mod.toml LICENSE README.md icon.png assets data src "$(MODS)/civilization/"
	horizon-launcher native-build "$(CURDIR)/$(MODS)" --instance $(INSTANCE) --version "$(BASE)" $(TRUST)

	@$(VERSION)

survival: MODE =
survival: WORLD = Civilization-Survival
survival: GAME_DIR = $(shell horizon-launcher instance list --json | python3 -c 'import json,sys; print(next(i["home"] for i in json.load(sys.stdin) if i["id"]=="$(INSTANCE)"))')
survival: runtime native
	@build=$$($(VERSION)) && "$(VERSIONS)/$$build/horizon-client" $(ARGS)

smoke:
	python3 scripts/smoke.py "$(VERSIONS)/$(BASE)/horizon-ctl"

verify: check test pack smoke
