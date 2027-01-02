# Opt-in only. Provision the pinned tools and build polean-audit first.
SMT_PYTHON = uv run --no-project --python 3.12.13 --with jsonschema==4.26.0 \
	--with z3-solver==4.15.4.0 --with cvc5==1.3.2

.DELETE_ON_ERROR:
.PHONY: report test
report: .polean/search.jsonl

.polean/search.jsonl: test
	$(SMT_PYTHON) python validation/smt_spike.py > $@

test:
	POLEAN_SMT_TEST=1 PYTHONPATH=validation $(SMT_PYTHON) \
		--with pytest==8.4.2 --with hypothesis==6.168.5 python -m pytest -q validation/smt
