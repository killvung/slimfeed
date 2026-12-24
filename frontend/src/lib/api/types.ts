import type { components } from './schema';

type Schemas = components['schemas'];

export type Connector = Schemas['Connector'];
export type ConnectorConfigField = Schemas['ConnectorConfigField'];
export type ConnectorPatch = Schemas['ConnectorPatch'];
export type ConnectorFetch = Schemas['ConnectorFetch'];
export type Credentials = Schemas['Credentials'];
export type ErrorBody = Schemas['ErrorBody'];
export type FeedItem = Schemas['FeedItem'];
export type FetchResult = Schemas['FetchResult'];
export type FeedCandidate = Schemas['FeedCandidate'];
export type PreviewItem = Schemas['PreviewItem'];
export type Me = Schemas['Me'];
export type Rule = Schemas['Rule'];
export type Cluster = Schemas['Cluster'];
