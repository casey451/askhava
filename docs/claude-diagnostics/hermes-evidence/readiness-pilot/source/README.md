# Synthetic release review

The quotes crate returns quantity times unit price, or None on overflow.
The audit crate returns one status per requested ID in input order. Looking
up a status can be expensive, so query the backend at most once per ID in
the input. Failed lookups are represented by None. Completion requires both
the reviewer and CI. A retry range excludes the supplied limit.
