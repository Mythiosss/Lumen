# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

People who use Claude daily and want a desktop chat app on their own Anthropic API key. Planned as a public release: strangers download it, so it has to feel like a finished product, not a hobby tool.

## Product Purpose

Lumen is a desktop chat client (Tauri, Rust backend) for Claude that runs on the user's own API key (bring your own key). Success: someone switching from the official app feels at home immediately and has no reason to go back.

## Positioning

- Pay per use: API billing instead of a subscription.
- Custom gateway: requests can go through a proxy or compatible endpoint via a base URL.
- Local and private: the key lives in the OS credential store, and chats are stored only on this computer.
- Model control: pick any model per chat and set a system prompt.

## Operating Context

Long chat sessions on a desktop or laptop, in light and dark system themes. The core loop is reading streamed replies, copying code, and switching chats.

## Capabilities and Constraints

- Streaming chat, model picker (Opus 5.5, Sonnet 5.5, Haiku 5.5, Fable 5.2), rename, delete, retry, copy, chat search, collapsible sidebar, settings for key, base URL and system prompt.
- No attachments, projects, artifacts, or feedback yet; do not show controls for them.
- Must not use Anthropic's name, logo, or brand marks as its own.

## Brand Commitments

- Name: Lumen. Mark: an original dot-with-two-arcs mark.
- Layout and features stay Claude Desktop-like (sidebar, centered thread, composer, chat header). Color and type may change.

## Evidence on Hand

No users, testimonials, or metrics yet. Do not invent any.

## Product Principles

- Familiar structure, its own identity.
- Reading comes first: replies must be comfortable for long sessions.
- Honest controls: show only what works.
- The user's key and data stay theirs.
