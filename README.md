# X For You Feed Algorithm

This repository contains the core recommendation system powering the "For You" feed on X. It combines in-network content (from accounts you follow) with out-of-network content (discovered through ML-based retrieval) and ranks everything using a Grok-based transformer model.

> **Note:** The transformer implementation is ported from the [Grok-1 open source release](https://github.com/xai-org/grok-1) by xAI, adapted for recommendation system use cases.

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

## Table of Contents

- [Overview](#overview)
- [System Architecture](#system-architecture)
- [Components](#components)
  - [Home Mixer](#home-mixer)
  - [Thunder](#thunder)
  - [Phoenix](#phoenix)
  - [Candidate Pipeline](#candidate-pipeline)
- [How It Works](#how-it-works)
  - [Pipeline Stages](#pipeline-stages)
  - [Scoring and Ranking](#scoring-and-ranking)
  - [Filtering](#filtering)
- [Key Design Decisions](#key-design-decisions)
- [Technology Stack](#technology-stack)
- [Getting Started](#getting-started)
  - [Prerequisites](#prerequisites)
  - [Installation](#installation)
  - [Running the Services](#running-the-services)
- [Development](#development)
  - [Project Structure](#project-structure)
  - [Testing](#testing)
- [Contributing](#contributing)
- [License](#license)

---

## Overview

The For You feed algorithm retrieves, ranks, and filters posts from two sources:

1. **In-Network (Thunder)**: Posts from accounts you follow
2. **Out-of-Network (Phoenix Retrieval)**: Posts discovered from a global corpus

Both sources are combined and ranked together using **Phoenix**, a Grok-based transformer model that predicts engagement probabilities for each post. The final score is a weighted combination of these predicted engagements.

We have eliminated every single hand-engineered feature and most heuristics from the system. The Grok-based transformer does all the heavy lifting by understanding your engagement history (what you liked, replied to, shared, etc.) and using that to determine what content is relevant to you.

---

## System Architecture

```
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│                                    FOR YOU FEED REQUEST                                     │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
                                               │
                                               ▼
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│                                         HOME MIXER                                          │
│                                    (Orchestration Layer)                                    │
├─────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                             │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                   QUERY HYDRATION                                   │   │
│   │  ┌──────────────────────────┐    ┌──────────────────────────────────────────────┐   │   │
│   │  │ User Action Sequence     │    │ User Features                                │   │   │
│   │  │ (engagement history)     │    │ (following list, preferences, etc.)          │   │   │
│   │  └──────────────────────────┘    └──────────────────────────────────────────────┘   │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                  CANDIDATE SOURCES                                  │   │
│   │         ┌─────────────────────────────┐    ┌────────────────────────────────┐       │   │
│   │         │        THUNDER              │    │     PHOENIX RETRIEVAL          │       │   │
│   │         │    (In-Network Posts)       │    │   (Out-of-Network Posts)       │       │   │
│   │         │                             │    │                                │       │   │
│   │         │  Posts from accounts        │    │  ML-based similarity search    │       │   │
│   │         │  you follow                 │    │  across global corpus          │       │   │
│   │         └─────────────────────────────┘    └────────────────────────────────┘       │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                      HYDRATION                                      │   │
│   │  Fetch additional data: core post metadata, author info, media entities, etc.       │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                      FILTERING                                      │   │
│   │  Remove: duplicates, old posts, self-posts, blocked authors, muted keywords, etc.   │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                       SCORING                                       │   │
│   │  ┌──────────────────────────┐                                                       │   │
│   │  │  Phoenix Scorer          │    Grok-based Transformer predicts:                   │   │
│   │  │  (ML Predictions)        │    P(like), P(reply), P(repost), P(click)...          │   │
│   │  └──────────────────────────┘                                                       │   │
│   │               │                                                                     │   │
│   │               ▼                                                                     │   │
│   │  ┌──────────────────────────┐                                                       │   │
│   │  │  Weighted Scorer         │    Weighted Score = Σ (weight × P(action))            │   │
│   │  │  (Combine predictions)   │                                                       │   │
│   │  └──────────────────────────┘                                                       │   │
│   │               │                                                                     │   │
│   │               ▼                                                                     │   │
│   │  ┌──────────────────────────┐                                                       │   │
│   │  │  Author Diversity        │    Attenuate repeated author scores                   │   │
│   │  │  Scorer                  │    to ensure feed diversity                           │   │
│   │  └──────────────────────────┘                                                       │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                                      SELECTION                                      │   │
│   │                    Sort by final score, select top K candidates                     │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                              │                                              │
│                                              ▼                                              │
│   ┌─────────────────────────────────────────────────────────────────────────────────────┐   │
│   │                              FILTERING (Post-Selection)                             │   │
│   │                 Visibility filtering (deleted/spam/violence/gore etc)               │   │
│   └─────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                                                             │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
                                               │
                                               ▼
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│                                     RANKED FEED RESPONSE                                    │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## Components

### Home Mixer

**Location:** [`home-mixer/`](home-mixer/)

The orchestration layer that assembles the For You feed. It leverages the `CandidatePipeline` framework with the following stages:

| Stage | Description |
|-------|-------------|
| Query Hydrators | Fetch user context (engagement history, following list) |
| Sources | Retrieve candidates from Thunder and Phoenix |
| Hydrators | Enrich candidates with additional data |
| Filters | Remove ineligible candidates |
| Scorers | Predict engagement and compute final scores |
| Selector | Sort by score and select top K |
| Post-Selection Filters | Final visibility and dedup checks |
| Side Effects | Cache request info for future use |

The server exposes a gRPC endpoint (`ScoredPostsService`) that returns ranked posts for a given user.

**Key Files:**
- `main.rs` - Server entry point with gRPC configuration
- `server.rs` - Service implementation
- `candidate_pipeline/` - Pipeline configuration and execution

---

### Thunder

**Location:** [`thunder/`](thunder/)

An in-memory post store and realtime ingestion pipeline that tracks recent posts from all users. It:

- Consumes post create/delete events from Kafka
- Maintains per-user stores for original posts, replies/reposts, and video posts
- Serves "in-network" post candidates from accounts the requesting user follows
- Automatically trims posts older than the retention period

Thunder enables sub-millisecond lookups for in-network content without hitting an external database.

**Key Files:**
- `main.rs` - Server entry point with Kafka consumer setup
- `thunder_service.rs` - gRPC service implementation
- `posts/post_store.rs` - In-memory post storage and retrieval
- `kafka/` - Kafka consumer and event processing

---

### Phoenix

**Location:** [`phoenix/`](phoenix/)

The ML component with two main functions:

#### 1. Retrieval (Two-Tower Model)
Finds relevant out-of-network posts:
- **User Tower**: Encodes user features and engagement history into an embedding
- **Candidate Tower**: Encodes all posts into embeddings
- **Similarity Search**: Retrieves top-K posts via dot product similarity

#### 2. Ranking (Transformer with Candidate Isolation)
Predicts engagement probabilities for each candidate:
- Takes user context (engagement history) and candidate posts as input
- Uses special attention masking so candidates cannot attend to each other
- Outputs probabilities for each action type (like, reply, repost, click, etc.)

**Key Files:**
- `grok.py` - Transformer architecture ported from Grok-1
- `recsys_model.py` - Ranking model with candidate isolation
- `recsys_retrieval_model.py` - Two-tower retrieval model
- `run_ranker.py` - Ranking inference script
- `run_retrieval.py` - Retrieval inference script

See [`phoenix/README.md`](phoenix/README.md) for detailed architecture documentation.

---

### Candidate Pipeline

**Location:** [`candidate-pipeline/`](candidate-pipeline/)

A reusable framework for building recommendation pipelines. Defines traits for:

| Trait | Purpose |
|-------|------------|
| `Source` | Fetch candidates from a data source |
| `Hydrator` | Enrich candidates with additional features |
| `Filter` | Remove candidates that shouldn't be shown |
| `Scorer` | Compute scores for ranking |
| `Selector` | Sort and select top candidates |
| `SideEffect` | Run async side effects (caching, logging) |

The framework runs sources and hydrators in parallel where possible, with configurable error handling and logging.

**Key Files:**
- `candidate_pipeline.rs` - Core pipeline execution logic
- `source.rs`, `hydrator.rs`, `filter.rs`, `scorer.rs`, `selector.rs` - Trait definitions
- `query_hydrator.rs` - Query enrichment trait
- `side_effect.rs` - Async side effect execution

---

## How It Works

### Pipeline Stages

1. **Query Hydration**: Fetch the user's recent engagements history and metadata (eg. following list)

2. **Candidate Sourcing**: Retrieve candidates from:
   - **Thunder**: Recent posts from followed accounts (in-network)
   - **Phoenix Retrieval**: ML-discovered posts from the global corpus (out-of-network)

3. **Candidate Hydration**: Enrich candidates with:
   - Core post data (text, media, etc.)
   - Author information (username, verification status)
   - Video duration (for video posts)
   - Subscription status

4. **Pre-Scoring Filters**: Remove posts that are:
   - Duplicates
   - Too old
   - From the viewer themselves
   - From blocked/muted accounts
   - Containing muted keywords
   - Previously seen or recently served
   - Ineligible subscription content

5. **Scoring**: Apply multiple scorers sequentially:
   - **Phoenix Scorer**: Get ML predictions from the Phoenix transformer model
   - **Weighted Scorer**: Combine predictions into a final relevance score
   - **Author Diversity Scorer**: Attenuate repeated author scores for diversity
   - **OON Scorer**: Adjust scores for out-of-network content

6. **Selection**: Sort by score and select the top K candidates

7. **Post-Selection Processing**: Final validation of post candidates to be served

---

### Scoring and Ranking

The Phoenix Grok-based transformer model predicts probabilities for multiple engagement types:

```
Predictions:
├── P(favorite)
├── P(reply)
├── P(repost)
├── P(quote)
├── P(click)
├── P(profile_click)
├── P(video_view)
├── P(photo_expand)
├── P(share)
├── P(dwell)
├── P(follow_author)
├── P(not_interested)
├── P(block_author)
├── P(mute_author)
└── P(report)
```

The **Weighted Scorer** combines these into a final score:

```
Final Score = Σ (weight_i × P(action_i))
```

Positive actions (like, repost, share) have positive weights. Negative actions (block, mute, report) have negative weights, pushing down content the user would likely dislike.

---

### Filtering

Filters run at two stages:

**Pre-Scoring Filters:**
| Filter | Purpose |
|--------|------------|
| `DropDuplicatesFilter` | Remove duplicate post IDs |
| `CoreDataHydrationFilter` | Remove posts that failed to hydrate core metadata |
| `AgeFilter` | Remove posts older than threshold |
| `SelfpostFilter` | Remove user's own posts |
| `RepostDeduplicationFilter` | Dedupe reposts of same content |
| `IneligibleSubscriptionFilter` | Remove paywalled content user can't access |
| `PreviouslySeenPostsFilter` | Remove posts user has already seen |
| `PreviouslyServedPostsFilter` | Remove posts already served in session |
| `MutedKeywordFilter` | Remove posts with user's muted keywords |
| `AuthorSocialgraphFilter` | Remove posts from blocked/muted authors |

**Post-Selection Filters:**
| Filter | Purpose |
|--------|------------|
| `VFFilter` | Remove posts that are deleted/spam/violence/gore etc. |
| `DedupConversationFilter` | Deduplicate multiple branches of the same conversation thread |

---

## Key Design Decisions

### 1. No Hand-Engineered Features
The system relies entirely on the Grok-based transformer to learn relevance from user engagement sequences. No manual feature engineering for content relevance. This significantly reduces the complexity in our data pipelines and serving infrastructure.

### 2. Candidate Isolation in Ranking
During transformer inference, candidates cannot attend to each other—only to the user context. This ensures the score for a post doesn't depend on which other posts are in the batch, making scores consistent and cacheable.

### 3. Hash-Based Embeddings
Both retrieval and ranking use multiple hash functions for embedding lookup, enabling efficient feature representation without large embedding tables.

### 4. Multi-Action Prediction
Rather than predicting a single "relevance" score, the model predicts probabilities for many actions. This allows the system to optimize for different engagement types and penalize negative signals.

### 5. Composable Pipeline Architecture
The `candidate-pipeline` crate provides a flexible framework for building recommendation pipelines with:
- Separation of pipeline execution and monitoring from business logic
- Parallel execution of independent stages and graceful error handling
- Easy addition of new sources, hydrations, filters, and scorers

---

## Technology Stack

### Backend Services (Rust)
- **Language**: Rust (async/await with Tokio runtime)
- **RPC Framework**: gRPC with Tonic
- **HTTP Server**: Axum
- **Kafka**: Event streaming for real-time post ingestion
- **Logging**: env_logger with structured logging

### ML Components (Python)
- **Framework**: JAX with Haiku
- **Model**: Transformer architecture from Grok-1
- **Python Version**: ≥3.11
- **Package Manager**: uv

### Infrastructure
- **Protocol**: gRPC with compression (Gzip, Zstd)
- **Serialization**: Protocol Buffers
- **Concurrency**: Async/await with parallel execution
- **Monitoring**: Built-in metrics and stats logging

---

## Getting Started

### Prerequisites

**For Rust Services (Home Mixer, Thunder):**
- Rust toolchain (latest stable)
- Protocol Buffer compiler (`protoc`)
- Kafka cluster (for Thunder)

**For Python ML Components (Phoenix):**
- Python ≥3.11
- [uv](https://docs.astral.sh/uv/getting-started/installation/) package manager

### Installation

#### 1. Clone the Repository
```bash
git clone https://github.com/your-org/x-for-you-algorithm.git
cd x-for-you-algorithm
```

#### 2. Install Rust Dependencies
```bash
# Install Rust if not already installed
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Build all Rust components
cargo build --release
```

#### 3. Install Python Dependencies (Phoenix)
```bash
cd phoenix

# Install uv if not already installed
curl -LsSf https://astral.sh/uv/install.sh | sh

# Install dependencies
uv sync
```

### Running the Services

#### Home Mixer
```bash
cd home-mixer
cargo run --release -- \
  --grpc-port 50051 \
  --metrics-port 9090 \
  --reload-interval-minutes 60 \
  --chunk-size 100
```

#### Thunder
```bash
cd thunder
cargo run --release -- \
  --grpc-port 50052 \
  --http-port 8080 \
  --kafka-brokers localhost:9092 \
  --kafka-topic posts \
  --post-retention-seconds 604800 \
  --max-concurrent-requests 1000
```

#### Phoenix Ranking
```bash
cd phoenix
uv run run_ranker.py
```

#### Phoenix Retrieval
```bash
cd phoenix
uv run run_retrieval.py
```

---

## Development

### Project Structure

```
.
├── candidate-pipeline/     # Reusable pipeline framework (Rust)
│   ├── candidate_pipeline.rs
│   ├── filter.rs
│   ├── hydrator.rs
│   ├── scorer.rs
│   ├── selector.rs
│   └── source.rs
├── home-mixer/            # Feed orchestration service (Rust)
│   ├── candidate_hydrators/
│   ├── candidate_pipeline/
│   ├── filters/
│   ├── query_hydrators/
│   ├── scorers/
│   ├── selectors/
│   ├── side_effects/
│   ├── sources/
│   ├── main.rs
│   └── server.rs
├── thunder/               # In-memory post store (Rust)
│   ├── kafka/
│   ├── posts/
│   ├── main.rs
│   └── thunder_service.rs
└── phoenix/               # ML ranking and retrieval (Python/JAX)
    ├── grok.py
    ├── recsys_model.py
    ├── recsys_retrieval_model.py
    ├── run_ranker.py
    ├── run_retrieval.py
    └── pyproject.toml
```

### Testing

#### Rust Tests
```bash
# Run all tests
cargo test

# Run tests for a specific component
cargo test -p candidate-pipeline
cargo test -p home-mixer
cargo test -p thunder
```

#### Python Tests (Phoenix)
```bash
cd phoenix
uv run pytest test_recsys_model.py test_recsys_retrieval_model.py
```

### Code Style

**Rust:**
- Follow standard Rust formatting: `cargo fmt`
- Run linter: `cargo clippy`

**Python:**
- Formatting: Ruff (configured in `pyproject.toml`)
- Line length: 100 characters
- Indent: 4 spaces

---

## Contributing

We welcome contributions! Please follow these guidelines:

1. **Code of Conduct**: Be excellent to each other (see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md))
2. **Fork and Branch**: Create a feature branch from `main`
3. **Test**: Ensure all tests pass before submitting
4. **Format**: Run formatters (`cargo fmt`, `ruff format`)
5. **Commit Messages**: Use clear, descriptive commit messages
6. **Pull Request**: Submit a PR with a detailed description of changes

### Areas for Contribution
- Performance optimizations
- Additional filters and scorers
- Improved documentation
- Test coverage
- Bug fixes

---

## License

This project is licensed under the Apache License 2.0. See [LICENSE](LICENSE) for details.

```
Copyright 2026 X.AI Corp.

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

---

## Acknowledgments

- **Grok-1 Transformer**: The transformer architecture is ported from the [Grok-1 open source release](https://github.com/xai-org/grok-1) by xAI
- **JAX & Haiku**: ML framework by Google DeepMind
- **Rust Community**: For excellent async runtime and gRPC libraries

---

## Contact & Support

For questions, issues, or discussions:
- **Issues**: [GitHub Issues](https://github.com/your-org/x-for-you-algorithm/issues)
- **Discussions**: [GitHub Discussions](https://github.com/your-org/x-for-you-algorithm/discussions)

---

**Built with ❤️ by the X Engineering Team**
