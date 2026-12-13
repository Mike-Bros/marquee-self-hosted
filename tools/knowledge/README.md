# Knowledge layer tools

`knowledge_layer.py` is the local evidence store, typed claim graph and
retrieval CLI. `source_checks.py` re-reads repository files for the validator.
`test_knowledge_layer.py` holds the standard library tests.

Start with `docs/KNOWLEDGE-LAYER.md` at the repository root. Short version:

```powershell
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db init
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db ingest
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db validate --slice <slice-id>
py -m unittest discover -s tools/knowledge -p "test_*.py" -v
```

The store under `.knowledge/` is git ignored. The tool is standard library only
and makes no network call.
