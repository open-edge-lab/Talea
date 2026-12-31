---
title: 0007-nome-talea
date: 2026-12-25
deciders: [Andrea]
tags: [prodotto, marchio]
status: accepted
links: { related: [decisions/0012-licenza-apache-2-0, roadmap/2026-12-25-fase-6-distribuzione-v1] }
---

# 0007 — Il prodotto si chiama Talea

## Context

Il nome di lavoro era "open-git". La policy del marchio Git richiede un permesso scritto per usare
"Git" come parte del nome di un prodotto, ed esiste già un client Git chiamato opengit.

## Decision

Il prodotto si chiama **Talea**, comando `talea`: il rametto da cui nasce una nuova pianta, come un
branch o un clone. Nome, porta e cartelle stanno in un solo file, `talea-core/src/product.rs`.

## Alternatives considered

- **Fronda**, **Innesto**: liberi anche loro su crates.io e npm, meno immediati.
- **Tenere open-git come nome provvisorio**: avrebbe rimandato comando, cartelle e app OAuth.

## Consequences

- `talea` è libero su crates.io e npm. Un controllo dei marchi registrati resta da fare prima di
  pubblicare.
- La cartella del progetto si è chiamata `open-git` fino al 31 dicembre 2026, poi `talea`.
