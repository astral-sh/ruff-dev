Native RSS for the bundled patch, one uninstrumented run per executable. Separate debug runs were used for file hashes. Other untimed checks used the VM during this audit. Use batch medians when available.

| Project | Threads | Baseline peak KiB | Candidate peak KiB | Difference KiB | Difference % |
|---|---:|---:|---:|---:|---:|
| fastapi | 1 | 96804 | 96544 | -260 | -0.27 |
| fastapi | 4 | 101736 | 103256 | +1520 | +1.49 |
| aiohttp | 1 | 105592 | 105716 | +124 | +0.12 |
| aiohttp | 4 | 111000 | 110600 | -400 | -0.36 |
| black | 1 | 99092 | 99188 | +96 | +0.10 |
| black | 4 | 105548 | 107112 | +1564 | +1.48 |
| httpcore | 1 | 53040 | 53516 | +476 | +0.90 |
| httpcore | 4 | 58808 | 58380 | -428 | -0.73 |
| requests | 1 | 61616 | 61476 | -140 | -0.23 |
| requests | 4 | 67164 | 68184 | +1020 | +1.52 |
| boto3 | 1 | 57800 | 57656 | -144 | -0.25 |
| boto3 | 4 | 62252 | 62288 | +36 | +0.06 |
| typer | 1 | 75692 | 75768 | +76 | +0.10 |
| typer | 4 | 81388 | 81876 | +488 | +0.60 |
| jinja | 1 | 83260 | 83132 | -128 | -0.15 |
| jinja | 4 | 89500 | 90344 | +844 | +0.94 |
| uvicorn | 1 | 64280 | 64360 | +80 | +0.12 |
| uvicorn | 4 | 69764 | 69836 | +72 | +0.10 |
| markitdown | 1 | 65456 | 65404 | -52 | -0.08 |
| markitdown | 4 | 74504 | 74464 | -40 | -0.05 |
| flask | 1 | 81720 | 81720 | +0 | +0.00 |
| flask | 4 | 87852 | 87500 | -352 | -0.40 |
| httpx | 1 | 64412 | 64700 | +288 | +0.45 |
| httpx | 4 | 69720 | 69456 | -264 | -0.38 |
| wheel | 1 | 51756 | 52604 | +848 | +1.64 |
| wheel | 4 | 58012 | 58112 | +100 | +0.17 |
