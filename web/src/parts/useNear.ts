import { useEffect, useState, type RefObject } from 'react';

/** Whether something has come near what can be seen. Once it has, it stays so. */
export function useNear(box: RefObject<Element | null>, always = false) {
  const [near, setNear] = useState(always);
  useEffect(() => {
    if (near) return;
    // Newer than the types: the distance also counts inside areas that scroll.
    const options = { rootMargin: '1200px', scrollMargin: '1200px' } as IntersectionObserverInit;
    const watch = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setNear(true),
      options,
    );
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [near]);
  return near;
}
