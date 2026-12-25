import { createContext, useContext } from 'react';

type OpenFile = (path: string, heading?: string) => void;

const Context = createContext<OpenFile>(() => {});

export const OpenFileProvider = Context;

/** Shows a file of the open project, from wherever the user is, and a heading in it if it has that. */
export const useOpenFile = () => useContext(Context);
