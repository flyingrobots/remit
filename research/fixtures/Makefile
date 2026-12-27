FIXTURE_DIR := $(dir $(lastword $(MAKEFILE_LIST)))
PYTHON ?= python3.13
SUITE ?= all
PARLEY ?= $(HOME)/git/parley-vous
CLAIMS ?= $(HOME)/Downloads/contextual-claims
WARP ?= $(HOME)/git/git-warp
export PARLEY CLAIMS WARP SUITE

.PHONY: native docker images
native docker:
	$(PYTHON) -IB "$(FIXTURE_DIR)stage.py" $@ "$$SUITE"

docker: images

# Compose needs the mounted tool images locally before it creates the test container.
images:
	@set -efu; \
	config=$$(REMIT_FIXTURE_DIR=. docker compose -f "$(FIXTURE_DIR)compose.yaml" config --format json); \
	refs=$$(printf '%s\n' "$$config" | jq -er '.services.check | .image, (.volumes[] | select(.type == "image").source)'); \
	for ref in $$refs; do \
	  docker image inspect "$$ref" >/dev/null 2>&1 || docker pull "$$ref"; \
	done
