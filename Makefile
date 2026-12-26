# Short commands for working on Laftly. CONTRIBUTING.md explains when to use each one.
.PHONY: help run demo test check

help: ## List the commands
	@grep -E '^[a-z]+:.*## ' $(MAKEFILE_LIST) | sed -E 's/^([a-z]+):.*## /  make \1	/'

run: ## Run Laftly locally with fake vendors and a new database
	python3 dev/local.py run

demo: ## Run Laftly already filled with fake businesses, quotes and jobs
	python3 dev/demo.py

test: ## Test one module's own code, for example: make test MODULE=payments
	@test -n "$(MODULE)" || { echo "Name a module from app/, for example: make test MODULE=payments"; exit 2; }
	python3 dev/local.py test $(MODULE)

check: ## Run most of what GitHub checks (Debian or Ubuntu; README.md says what it needs)
	bash scripts/smoke.sh
