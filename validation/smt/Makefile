# Opt-in only. Provision the pinned tools and build polean-audit first.
.PHONY: test
test:
	POLEAN_SMT_TEST=1 PYTHONPATH=validation uv run --no-project --python 3.12.13 \
		--with pytest==8.4.2 --with jsonschema==4.26.0 --with z3-solver==4.15.4.0 \
		--with cvc5==1.3.2 python -m pytest -q validation/smt
