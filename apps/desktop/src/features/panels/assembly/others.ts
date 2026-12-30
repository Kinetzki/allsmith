import type { Assembly, Instance } from "../../../shared/contract";
import { memberId } from "../../../shared/model/members";

/** What else shows the same part or board. */
export const others = ({ instances }: Assembly, instance: Instance): Instance[] =>
  instances.filter((other) => other.id !== instance.id && memberId(other) === memberId(instance));

/** Such as `the other Screw`, or `the 7 others of Screw`. */
export const andTheOthers = (amount: number, name: string): string =>
  amount === 1 ? `the other ${name}` : `the ${amount} others of ${name}`;
