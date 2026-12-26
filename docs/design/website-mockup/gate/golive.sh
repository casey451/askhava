# After GoDaddy points at GitHub: put the ready laftly.com page live, then wait for the secure address.
D=$(curl -s "https://dns.google/resolve?name=laftly.com&type=A"); echo "$D" | grep -q 185.199.108.153 || { echo "GoDaddy not switched yet"; exit 1; }
cd /tmp/claude-0/wt-preview && git fetch -q origin website-live && git rm -rq . && git checkout FETCH_HEAD -- . && git commit -qm "laftly.com: coming soon page live" && git push -q origin HEAD:website-preview
for i in $(seq 1 90); do curl -sf https://laftly.com/ | grep -q "Coming soon" && { echo LIVE; exit; }; sleep 40; done; echo "page up, certificate still pending"
