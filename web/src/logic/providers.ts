import type { Provider } from '../api/types';
import type { Translate } from '../i18n';

/** The one whose address the user enters. */
export const isGateway = (provider: Provider) => provider.id === 'custom';

/** Services have the same name in every language. Only a gateway without a name of its own has words instead. */
export const nameIn = (provider: Provider, t: Translate) => (isGateway(provider) && !provider.named ? t('models.gateway') : provider.name);

export const withNames = (providers: Provider[], t: Translate) => providers.map((provider) => ({ ...provider, name: nameIn(provider, t) }));
