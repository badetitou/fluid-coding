import { createContext } from 'react';
import type { NowController } from '../pages/now/useNowSource';

export const NowContext = createContext<NowController | null>(null);
