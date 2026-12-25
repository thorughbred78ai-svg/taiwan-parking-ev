#!/usr/bin/env bash
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8926}"
echo "== health ==";        curl -s "$BASE/api/health"; echo
echo "== summary Taipei =="; curl -s "$BASE/api/summary?city=TaipeiOpen"; echo
echo "== search ==";         curl -s "$BASE/api/lots?city=TaipeiOpen&q=市府&limit=3"; echo
echo "== EV only ==";        curl -s "$BASE/api/lots?city=TaipeiOpen&only_ev=1&limit=3"; echo
echo "== nearby Taipei101 =="; curl -s "$BASE/api/nearby-address?city=TaipeiOpen&q=台北101&radius=1000"; echo
echo "== directory ==";      curl -s "$BASE/api/directory" | head -c 600; echo
