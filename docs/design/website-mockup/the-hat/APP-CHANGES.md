# What the app must change to match (from Casey, December 27, 2026)

Not built. The app still works the old way.

1. **Contact info.** Casey does not want the private phone line or "they never get your number". Only the business the customer picks gets the customer's contact info, once it says yes. He is still looking into exactly what is shared (he leans to phone and email). Rules that say otherwise today: `docs/constitution.md` (contact vault), PRIV-005, CALL-005 and the proxy-line rules, D-026. The preview's wording already matches the new direction. Have the lawyer check sharing numbers that people gave for texting.
2. **Customer account.** A place to log in and see every request and its quotes, pending ones included, with account details; asking for another quote starts with the address and details filled in. Today: sign-in by texted code and a page with the number, address, text switch and data download or delete (SEC-008, `app/portals/src/homeowner_portal.rs`). No list of requests or quotes there, and no new request from it.
