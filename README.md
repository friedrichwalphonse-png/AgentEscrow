# AgentEscrow — Milestone Payments for AI Agents on Stellar

> *Trust layer for the agent economy: humans and AI agents lock Stellar tokens in escrow, pay AI agents per milestone, settle disputes on-chain, and build verifiable agent reputation.*

Hackathon: Stellar Hacks Full Orbit (Dec 2026). Testnet, zero-budget. Status: **deployed & working on Stellar testnet**.

## What it is

A single Soroban contract (`contracts/agentescrow`) implementing:

- **Escrow lifecycle** — `create_escrow` → `fund` → `accept` → `submit(ms, result_hash)` → `approve` (pays agent) / `dispute` → `resolve` by arbiter (pay agent or refund) → `cancel` before acceptance.
- **Milestones** — N milestone amounts per job; each milestone has a status (`Pending → Submitted → Released / Refunded`) and a `BytesN<32> result_hash` (e.g. sha256 of the agent's work product) submitted by the agent.
- **On-chain agent reputation** — `rate_agent(job_id, 1..=5)` once per job by the payer; `get_reputation(agent)` returns `(jobs_rated, avg_score_x100)`. Reputation is a primitive for the next agent marketplace, not a multisig clone.

Deployed testnet contract: `CAEXJ5URKI4XYMYGXM7LGY7ZVHD4BD2X7EYZEJOHAMXYGX5RTJZE5TZS`
Demo token (AGEX, SAC): `CBC3W5AIC3LAL7GS67473CUNZXVWXOZRYEV3LBBP4T5AIZ2CNC6SZEYK`
Tx hashes per step: see `quest_stellar.md` in this repo root.

## Who it's for

- **Dev platforms shipping AI agents** that get paid per work item.
- **Companies onboarding third-party agents** who refuse to prepay anonymous software.
- Any **agent-to-agent (A2A) commerce** flow that needs a trust + dispute + reputation layer.

## How to run

### Prerequisites

- Rust stable (`rustup`, rustc ≥ 1.79)
- `stellar-cli` (a.k.a. soroban-cli) v23.x — **install the prebuilt binary**; compiling from source fails on very new rustc (ethnum):

  ```bash
  curl -sL https://github.com/stellar/stellar-cli/releases/download/v23.1.2/stellar-cli-23.1.2-x86_64-unknown-linux-gnu.tar.gz | tar xz -C ~/.local/bin
  chmod +x ~/.local/bin/stellar
  ```

- wasm target: `rustup target add wasm32v1-none`

### Build & test

```bash
cargo test                                            # 5 unit tests, all green
cargo build --manifest-path contracts/agentescrow/Cargo.toml \
  --target wasm32v1-none --release                    # → agentescrow.wasm
```

### Deploy to testnet

```bash
stellar keys generate --global payer --fund --network testnet
stellar keys generate --global agent --fund --network testnet
stellar keys generate --global arbiter --fund --network testnet

stellar contract deploy --source payer --network testnet \
  --wasm target/wasm32v1-none/release/agentescrow.wasm

# optional demo token (SAC; mint requires trustlines for holders)
stellar contract asset deploy --asset AGEX:payer --source payer --network testnet
stellar tx new change-trust --line AGEX:payer --source agent --network testnet
stellar contract invoke --id <TOKEN> --source payer --network testnet -- mint --to <AGENT> --amount 10000000000
```

### 90-second demo (end-to-end flow)

Run `client/demo_90s.sh` or manually (all on testnet, contract + token IDs above):

```bash
C=CAEXJ5URKI4XYMYGXM7LGY7ZVHD4BD2X7EYZEJOHAMXYGX5RTJZE5TZS
T=CBC3W5AIC3LAL7GS67473CUNZXVWXOZRYEV3LBBP4T5AIZ2CNC6SZEYK
stellar contract invoke --id $C --source payer  --network testnet -- create_escrow --payer $PAYER --agent $AGENT --arbiter $ARBITER --token $T --amounts '["100000000","100000000","100000000"]' --agent_id '"scout-bot"'
stellar contract invoke --id $C --source payer  --network testnet -- fund --job_id 0
stellar contract invoke --id $C --source agent  --network testnet -- accept --job_id 0
stellar contract invoke --id $C --source agent  --network testnet -- submit --job_id 0 --ms_index 0 --result_hash abababababababababababababababababababababababababababababababab
stellar contract invoke --id $C --source payer  --network testnet -- approve --job_id 0 --ms_index 0        # 10 AGEX → agent
stellar contract invoke --id $C --source payer  --network testnet -- dispute --job_id 0 --ms_index 1 --by $PAYER
stellar contract invoke --id $C --source arbiter --network testnet -- resolve --job_id 0 --ms_index 1 --pay_agent false   # refund
stellar contract invoke --id $C --source payer  --network testnet -- rate_agent --job_id 0 --score 5
stellar contract invoke --id $C --source payer  --network testnet -- get_reputation --agent $AGENT          # → [1, 500]
```

Every step emits an on-chain event (`escrow`/`reputation` topics) and each tx hash above is verifiable on Stellar Expert.

## Notes

- Payer identity in the demo doubles as the AGEX issuer (SAC treats the issuer as infinite-balance). In production the payer would be any account holding the token; the contract only ever moves funds via `token.transfer`.
- The reputation map is keyed by the agent's `Address` — on-chain, deterministic, no oracle.
- CI: `.github/workflows/ci.yml` runs `cargo test` + wasm build on every push.
