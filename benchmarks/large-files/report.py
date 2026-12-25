"""Report native-only nearest-rank diagnostic samples."""
import json
import math
import sys

with open(sys.argv[1], encoding="utf-8") as source:
    data = json.load(source)
samples = data["samples"]
assert len(samples) == 100 and data["revoked"]
for key in samples[0]:
    values = sorted(row[key] for row in samples)
    print(key, *(values[math.ceil(len(values) * q) - 1] for q in (0.5, 0.95, 1)))
print("peakRssBytes", *data["peakRssBytes"])
