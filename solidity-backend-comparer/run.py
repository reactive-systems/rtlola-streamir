#!/bin/env python3

import json
import subprocess

subprocess.call(["cargo", "build", "--release"])
subprocess.call(["cargo", "build", "--release", "--manifest-path", "../rtlola2solidity/Cargo.toml"])

tests = json.load(open("tests.json", "rb"))
for test in tests:
	spec = test["spec"]
	traces = test["trace"]
	for trace in traces:
		if "streams" in test:
			args = ["../target/release/solidity-backend-comparer", spec, trace]
			for stream in test["streams"]:
				args.extend(["--output-streams", stream])
			subprocess.call(args)
		else:
			subprocess.call(["../target/release/solidity-backend-comparer", spec, trace])
