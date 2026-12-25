---
title: 0001-motore-rust-unico-con-piu-interfacce
date: 2026-12-25
deciders: [Andrea]
tags: [architettura, rust, tauri]
status: accepted
links: { related: [roadmap/2026-12-25-fase-0-fondamenta, roadmap/2026-12-25-dopo-la-v1], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# 0001 — Un solo motore in Rust con più interfacce

## Context

Talea deve funzionare come finestra desktop, dal browser tramite un servizio locale, da LLM
esterni via MCP e, dopo la v1, dal terminale. Il requisito più importante è la leggerezza.

## Decision

Tutta la logica sta in un motore Rust. Le interfacce sono adattatori sottili:

- **desktop**: Tauri 2, con la WebView di sistema;
- **browser**: servizio HTTPS locale che offre la stessa interfaccia React del desktop;
- **MCP** e **terminale**: eseguibile `talea`, senza WebView.

Desktop e web nascono insieme, il terminale arriva dopo la v1.

## Alternatives considered

- **Electron**: stessa interfaccia per desktop e web, ma porta con sé Chromium e Node. Servizio e
  terminale avrebbero comunque bisogno di Node.
- **.NET**: buono per servizio e terminale, ma manca un guscio HTML leggero e ufficiale per i tre
  sistemi operativi.
- **Interfaccia nativa in Rust (egui)**: finestra più leggera, ma diff ed editor dei conflitti
  andrebbero scritti da zero.

## Consequences

- La finestra desktop ha un peso minimo che non dipende da noi: la WebView di sistema occupava
  194 MB in un'app di Windows già aperta sul PC di sviluppo. La leggerezza vera sta nel servizio
  e nel terminale.
- Una funzione si scrive una volta sola e compare in tutte le interfacce.
- Su Linux la WebView è WebKitGTK: se il disegno del grafo risultasse lento, l'uso dal browser
  resta l'alternativa pronta.
