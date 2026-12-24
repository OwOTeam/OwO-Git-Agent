import { createContext, useContext } from 'react';

const Context = createContext<(path: string) => void>(() => {});

export const OpenFileProvider = Context;

/** Shows a file of the open project, from wherever the user is. */
export const useOpenFile = () => useContext(Context);
