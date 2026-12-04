#!/usr/bin/env python3
"""Per-stage latency of probe flips, from LUNARIS_FRAME_TRACE=1 logs.

Inputs (all wall clocks in ms since the epoch):
  --host    the agent's log (journalctl -o cat), host clock
  --client  the client's log, client clock
  --probe   probe.py's stderr ("<epoch s> flip N ..."), host clock
  --measure measure.py's stderr ("N: X ms (key at <epoch s>)"), client clock
  --offset  client clock minus host clock, ms (clockoff.py)

The client logs the luma of the middle of each decoded frame: after each
flip the first decoded frame whose middle has the new colour is the one
showing it. Its RTP timestamp leads back to the host (agent_in, then the
encoded, capture and service_frame lines just before it).
"""
import argparse
import re
import statistics

KV = re.compile(r"(\w+)=([-\d.]+)")


def trace_lines(path):
    for line in open(path, errors="replace"):
        i = line.find("frame_trace ")
        if i < 0:
            continue
        kind, _, rest = line[i + len("frame_trace "):].partition(" ")
        yield kind, {k: float(v) for k, v in KV.findall(rest)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", required=True)
    ap.add_argument("--client", required=True)
    ap.add_argument("--probe", required=True)
    ap.add_argument("--measure", required=True)
    ap.add_argument("--offset", type=float, required=True)
    a = ap.parse_args()
    off = a.offset

    host = list(trace_lines(a.host))
    client = list(trace_lines(a.client))
    flips = [float(l.split()[0]) * 1000 for l in open(a.probe) if " flip " in l]
    keys = [(float(m.group(2)) * 1000 - off, float(m.group(1)))
            for m in re.finditer(r":\s+([\d.]+) ms \(key at ([\d.]+)\)", open(a.measure).read())]

    first_pkt = {int(v["rtp"]): v["wall"] - off for k, v in client if k == "first_packet"}
    decoded = [(i, v) for i, (k, v) in enumerate(client) if k == "decoded" and v.get("frames", 0) > 0]
    sent = {int(v["rtp"]): v for k, v in host if k == "agent_sent"}
    agent_in = {int(v["rtp"]): i for i, (k, v) in enumerate(host) if k == "agent_in"}
    colours = [l.split()[3] for l in open(a.probe) if " flip " in l]
    # "<epoch> painted N": the probe's repaint returned (newer probe.py).
    painted = {int(l.split()[2]): float(l.split()[0]) * 1000 for l in open(a.probe) if " painted " in l}
    numbers = [int(l.split()[2]) for l in open(a.probe) if " flip " in l]

    rows = []
    for flip, colour, number in zip(flips, colours, numbers):
        key = next(((k, t) for k, t in keys if flip - 60 < k <= flip), None)
        if key is None:
            continue
        photon = key[0] + key[1]
        want = (lambda l: l > 180) if colour == "white" else (lambda l: 0 <= l < 60)
        found = next(((i, v) for i, v in decoded if v["wall"] - off > flip - 2 and want(v["luma"])), None)
        if found is None:
            continue
        dec_i, dec = found
        # The DMA-BUF renderer's lines (client-qml): handed over during the
        # decode, then imported and swapped by the render thread.
        dlv = next((v for k, v in reversed(client[:dec_i]) if k == "delivered"), None)
        imp = swp = None
        if dlv:
            owner = dlv["owner"]
            imp_i = next((j for j in range(dec_i, len(client))
                          if client[j][0] == "imported" and client[j][1]["owner"] == owner), None)
            if imp_i is not None:
                imp = client[imp_i][1]
                swp = next((v for k, v in client[imp_i:] if k == "swapped" and v["owner"] == owner), None)
        rtp = int(dec["rtp"])
        idx = agent_in.get(rtp)
        snt = sent.get(rtp)
        fp = first_pkt.get(rtp)
        if idx is None or not snt or fp is None:
            continue
        ain = host[idx][1]
        enc = next((v for k, v in reversed(host[:idx]) if k == "encoded"), None)
        cap = next((v for k, v in reversed(host[:idx]) if k == "capture"), None)
        svc = next((v for k, v in reversed(host[:idx]) if k == "service_frame"), None)
        if not (enc and cap):
            continue
        grab = svc["wall"] - svc["since_grab_ms"] if svc else None
        rows.append({
            # The input's way: client -> agent -> the host's desktop -> the probe.
            "key->flip (input)": flip - key[0],
            "flip->painted": (painted[number] - flip) if number in painted else float("nan"),
            "painted->grab": (grab - painted[number]) if (grab and number in painted) else float("nan"),
            "flip->grab": (grab - flip) if grab else float("nan"),
            "grab->pipeline": (cap["wall"] - grab) if grab else float("nan"),
            "encode": enc["wall"] - cap["wall"],
            "->agent_in": ain["wall"] - enc["wall"],
            "queue->writer": snt["start"] - ain["wall"],
            "send": snt["wall"] - snt["start"],
            "network": fp - snt["start"],
            "assemble": (dec["start"] - off) - fp,
            "decode": dec["wall"] - dec["start"],
            "decoded->imported": (imp["wall"] - dec["wall"]) if imp else float("nan"),
            "imported->swapped": (swp["wall"] - imp["wall"]) if (imp and swp) else float("nan"),
            "swapped->photon": (photon - (swp["wall"] - off)) if swp else float("nan"),
            "->photon": photon - (dec["wall"] - off),
            "TOTAL flip->photon": photon - flip,
        })

    print(f"{len(rows)} flips followed end to end (of {len(flips)})")
    if not rows:
        return
    for k in rows[0]:
        vals = sorted(r[k] for r in rows if r[k] == r[k])
        if not vals:
            continue
        p95 = vals[min(len(vals) - 1, int(len(vals) * 0.95))]
        print(f"{k:20s} median {statistics.median(vals):8.1f}  p95 {p95:8.1f}  "
              f"min {vals[0]:8.1f}  max {vals[-1]:8.1f}")


if __name__ == "__main__":
    main()
