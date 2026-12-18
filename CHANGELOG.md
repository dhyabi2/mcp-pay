# Changelog

## Unreleased

### Added

- `mcp-pay-schema`: `RailType::Nano` (`"nano"`) and `PaymentRail::nano`, a
  Nano (XNO) rail. Manifests may list it in `accepts`; the reference server
  does not settle it.

### Changed

- `mcp-pay-server`: x402 payments are now validated against the payment
  requirement the server issued (scheme, network, amount, recipient, asset,
  resource and validity window), sent to the facilitator together with those
  requirements, settled through the facilitator's `/settle` endpoint before
  the paid response is returned, and accepted at most once per nonce.
  Payment payloads must now include an amount, a recipient (`pay_to`), a
  nonce and an expiry, and the expiry may be at most `max_timeout_seconds`
  (60 s) plus 60 s of clock skew in the future. See
  `documentation/docs/payment-flow.md` for the payload shape.
- The facilitator request body is now
  `{ x402Version, paymentPayload, paymentRequirements }` instead of the bare
  payment payload.
