# Internal communication

Use direct function calls by default. Keep sequential work, return values and error handling together. For example, the download workflow calls the indexer, selects a release and submits it to the client directly.

## When to publish an event

Publish an event only when at least one other component has a concrete, independent reaction to the change. The consumer must already exist or be implemented with the event. One consumer is enough if the publisher can finish its work without waiting for that consumer's result.

Before adding an event, name the consumer and the action it takes today. If the only justification is a possible future feature, leave out the event, subscriber and supporting infrastructure.

For example, the UI stream can consume progress changes to update an open view. If the download workflow needs a result to choose its next step, use a direct call.

## Delivery

Publish changes to durable state after the transaction commits. Critical work must remain recoverable through [reconciliation](reconciliation.md#recovery) if a notification is missed.
