# Live testnet demo — AgentEscrow

Network: Stellar Testnet. Zero-value keys (friendbot).

- Contract ID: `CDKTM4AUVFKNNGEQFRHIENZT6BUKE4K3FOLLQD5Q4QCZRWOLA62IMMPH`
- Demo token (SAC): `CAEZCJEMH7D3WEIXCVDXARGPPFHK2EHH4SQQAQS26ECHUZ7L4NWUEGOH` (AGT, issuer demo)

Flow executed on-chain (job 0, 2 milestones, 25,000,000 stroops AGT):

| Step | Function | Result |
|---|---|---|
| create_escrow | payer=demo, agent=agent, arbiter=arbiter | job_id 0, event "created" |
| fund | payer | job.funded=true, contract holds 25,000,000 |
| accept | agent | job.accepted=true |
| submit | agent, milestone 0, result_hash 0x1111... | status=Submitted |
| approve | payer, milestone 0 | transfer 10,000,000 to agent, status=Released |
| rate_agent | payer, score 5 | reputation recorded |

get_reputation(agent) returns on-chain reputation; get_milestone(0,0) shows `Released` with the submitted `result_hash`.

Recent payer transactions (Horizon testnet, newest first):
- f5ba4820a2a48156d73b2bc039901d332bee406cba571158b5f06b3f5aaec12a
- 50c64ff9c85a14eb00d51141dbb00aa7a4edc8d6799021ae9bf735f0e8c7625a
- f131d2bf27e44ec0cad624885b4bf934e82ae8d25ada32488a3eaa2ba9fcf2bd
- fb1d727a974156789c061699a8bb855ff0ef3fdc97268ca5bd1ebe41ea92f2a9
- 1f8adb916238b7d1eb4a307fb071e563382b235247da0b1b19699680c3badb9b
