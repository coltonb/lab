#!/usr/bin/env bash
# Keep containers away from the instance metadata service. Whoever can reach it
# can act as this box, and so read the age key from OCI Vault.
# Only port 80: the same address is also the DNS server.
set -euo pipefail

metadata=169.254.169.254

# Add a rule at the top of its chain unless it is already there.
rule() {
  local chain=$1
  shift
  iptables -w -C "$chain" "$@" 2>/dev/null || iptables -w -I "$chain" "$@"
}

# Containers on Docker's networks. Before Docker has started, the chain is not
# there yet; Docker keeps it and these rules.
iptables -w -N DOCKER-USER 2>/dev/null || true
rule DOCKER-USER -d "$metadata" -p tcp --dport 80 -j REJECT
# cloudflared is on the host's network, so it is matched by its user.
rule OUTPUT -d "$metadata" -p tcp --dport 80 -m owner --uid-owner 65532 -j REJECT
