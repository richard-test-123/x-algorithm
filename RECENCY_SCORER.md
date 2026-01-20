# Recency Scorer Feature

## Overview

The **RecencyScorer** is a new scoring component that boosts recent content in the "For You" feed to surface fresh, timely posts. This enhancement ensures users see the most current and relevant content while maintaining the quality signals from the ML-based Phoenix transformer.

## Motivation

Social media feeds benefit from surfacing recent content because:

1. **Timeliness**: Breaking news, trending topics, and real-time conversations are more valuable when fresh
2. **User Engagement**: Users expect to see recent posts, not just historically popular ones
3. **Content Diversity**: Prevents older viral posts from dominating the feed indefinitely
4. **Balanced Ranking**: Complements ML predictions with temporal relevance

## Implementation

### Architecture

The RecencyScorer is integrated into the scoring pipeline between the `AuthorDiversityScorer` and `OONScorer`:

```
Pipeline Flow:
1. PhoenixScorer (ML predictions)
2. WeightedScorer (combine predictions)
3. AuthorDiversityScorer (diversity boost)
4. RecencyScorer (time-based boost) ← NEW
5. OONScorer (out-of-network adjustment)
```

### Algorithm

The scorer applies an exponential time-decay multiplier to post scores:

```
multiplier = floor + (base_boost - floor) × exp(-decay_rate × age_hours)
```

**Parameters:**
- `base_boost`: Maximum multiplier for brand new posts (default: 1.5 = 50% boost)
- `decay_rate`: Exponential decay per hour (default: 0.1 = ~10% decay/hour)
- `floor`: Minimum multiplier for old posts (default: 0.5 = 50% of original score)
- `half_life`: Time for boost to decay to 50% (calculated: ~6.93 hours)

**Behavior:**
- Posts < 1 hour old: Get maximum boost (1.5x)
- Posts at 6.93 hours: Get 50% of boost (1.0x)
- Posts > 24 hours: Approach minimum multiplier (0.5x)
- Posts without timestamp: Get neutral multiplier (1.0x)

### Code Changes

#### 1. Added `created_at_ms` field to `PostCandidate`

**File:** `home-mixer/candidate_pipeline/candidate.rs`

```rust
pub struct PostCandidate {
    // ... existing fields ...
    pub created_at_ms: Option<u64>,  // NEW: Post creation timestamp
}
```

#### 2. Created `RecencyScorer` implementation

**File:** `home-mixer/scorers/recency_scorer.rs`

Key features:
- Exponential time-decay function
- Configurable parameters (base_boost, decay_rate, floor)
- Handles missing timestamps gracefully
- Handles future timestamps (clock skew)
- Comprehensive unit tests

#### 3. Integrated into pipeline

**File:** `home-mixer/candidate_pipeline/phoenix_candidate_pipeline.rs`

```rust
let recency_scorer = Box::new(RecencyScorer::default());
let scorers: Vec<Box<dyn Scorer<ScoredPostsQuery, PostCandidate>>> = vec![
    phoenix_scorer,
    weighted_scorer,
    author_diversity_scorer,
    recency_scorer,  // NEW: Added to scoring pipeline
    oon_scorer,
];
```

#### 4. Created utility module

**File:** `candidate-pipeline/util.rs`

Provides helper functions for the candidate pipeline framework, including type name extraction for logging.

## Configuration

The RecencyScorer can be customized by adjusting its parameters:

```rust
// Default configuration (balanced)
RecencyScorer::default()  // base_boost=1.5, decay_rate=0.1, floor=0.5

// Aggressive recency boost
RecencyScorer::new(2.0, 0.15, 0.3)  // Stronger boost, faster decay, lower floor

// Conservative recency boost
RecencyScorer::new(1.2, 0.05, 0.7)  // Gentler boost, slower decay, higher floor
```

## Impact Analysis

### Positive Effects

1. **Fresher Feed**: Users see more recent content, improving perceived feed quality
2. **Breaking News**: Time-sensitive content surfaces faster
3. **Reduced Staleness**: Prevents old viral posts from dominating
4. **Balanced Signals**: Combines ML quality predictions with temporal relevance

### Considerations

1. **Quality vs. Recency Trade-off**: Very recent low-quality posts may rank higher than older high-quality posts
2. **Timestamp Dependency**: Requires accurate `created_at_ms` data from upstream hydrators
3. **Parameter Tuning**: Optimal parameters may vary by user segment or content type

## Testing

The implementation includes comprehensive unit tests:

```bash
# Run tests for RecencyScorer
cargo test --package home-mixer recency_scorer::tests
```

Test coverage:
- ✅ Brand new posts (0 age) get maximum boost
- ✅ 1-hour old posts get intermediate boost
- ✅ Very old posts (100+ hours) approach floor
- ✅ Half-life calculation is accurate
- ✅ Missing timestamps handled gracefully
- ✅ Future timestamps handled (clock skew)

## Monitoring

Key metrics to monitor:

1. **Score Distribution**: Track how recency affects final scores
2. **Feed Freshness**: Average age of served posts
3. **User Engagement**: CTR, dwell time on recent vs. older posts
4. **Quality Metrics**: Ensure quality doesn't degrade significantly

## Future Enhancements

Potential improvements:

1. **Dynamic Parameters**: Adjust boost/decay based on content type (news vs. evergreen)
2. **User Preferences**: Personalize recency weight based on user behavior
3. **Time-of-Day Awareness**: Stronger recency during peak hours
4. **Content-Type Specific**: Different decay rates for videos, images, text
5. **A/B Testing Framework**: Easy parameter experimentation

## References

- **Exponential Decay**: Common in recommendation systems (Reddit, Hacker News)
- **Half-Life Concept**: Borrowed from physics and chemistry
- **Time-Decay Functions**: Standard practice in information retrieval

## Authors

- Implementation: Blackbox AI
- Date: January 20, 2026
- Version: 1.0.0

## License

Apache License 2.0 (same as parent project)
