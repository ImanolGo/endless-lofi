"""Print medians of deep.py results per group, as a Markdown table.

    python tools/analysis/summarize.py name=dir [name=dir ...]

Each dir holds the JSON files deep.py wrote for one group of tracks (a
mood's renders, a set of references). Groups of four or more also show the
20th to 80th percentile.
"""

import glob
import json
import sys

import numpy as np

COLS = [
    ("lufs", 1), ("crest", 1), ("env_p95_p50", 1), ("pump_db", 1), ("perc_harm", 1),
    ("onsets_s", 1), ("flux", 3), ("loop_corr", 2), ("lra", 1), ("floor_p2_rel", 0),
    ("side_mid", 0), ("w_mid", 0), ("w_hi", 0), ("lr_corr", 2), ("slope_db_oct", 1),
    ("centroid", 0), ("roll85", 0), ("roll99", 0), ("o31.5", 0), ("o63", 0),
    ("o2000", 0), ("o4000", 0), ("o8000", 0), ("o16000", 0),
]

if __name__ == "__main__":
    print("| Group (n) | " + " | ".join(c for c, _ in COLS) + " |")
    print("|---" * (len(COLS) + 1) + "|")
    for arg in sys.argv[1:]:
        name, folder = arg.split("=", 1)
        tracks = [json.load(open(p)) for p in sorted(glob.glob(folder + "/*.json"))]
        row = []
        for col, digits in COLS:
            v = [t[col] for t in tracks if t.get(col) is not None]
            cell = f"{np.median(v):.{digits}f}"
            if len(tracks) >= 4:
                cell += f" ({np.percentile(v, 20):.{digits}f}..{np.percentile(v, 80):.{digits}f})"
            row.append(cell)
        print(f"| {name} ({len(tracks)}) | " + " | ".join(row) + " |")
