# Hackathon notes — Stellar Hacks: Full Orbit

## One-command test
```bash
cargo test --manifest-path contracts/agentescrow/Cargo.toml
```
Expected: `test result: ok. 5 passed; 0 failed`.

## Demo flow (90 seconds, testnet)
```bash
stellar contract invoke --id <CONTRACT_ID> --source demo --network testnet -- \
  create --payer <PAYER_G> --agent <AGENT_G> --arbiter <ARBITER_G> \
  --token <USDC_TESTNET_C> --amounts '[10000000,15000000]' --deadline 1735689600
# then: fund -> submit(milestone 0, result_hash) -> approve -> release -> rate_agent
```

## Deploy
```bash
stellar keys generate --global demo --fund
stellar contract build --manifest-path contracts/agentescrow/Cargo.toml
stellar contract deploy --wasm target/wasm32-unknown-unknown/release/agentescrow.wasm \
  --source demo --network testnet
```

## Environment variables
None required. Testnet keys are zero-value (friendbot-funded).

## Deployed instance
- Network: Stellar Testnet (zero-value keys)
- Contract ID / tx hashes: filled at submission (see docs/demo.md)
