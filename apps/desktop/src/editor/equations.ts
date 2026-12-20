import { dlg } from './elements';
import { graphics } from './graphics';
import { cancel, current, edit, onDismiss, paper, show, state, tip } from './session';
import type { Item } from './model';
import { createTypesetter } from './tex';
import { openEquation } from './equation-dialog';

const params = createTypesetter(graphics);

export const SciEquations = {
  params,
  open(node?: Item) {
    openEquation(
      {
        dlg,
        onDismiss,
        graphics,
        params,
        activePage: () => state.activePage,
        current,
        paper,
        show,
        cancel,
        edit,
        tip,
      },
      node,
    );
  },
};
