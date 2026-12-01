/**
 * Creates a union type of the values of an object type.
 *
 * Optionally, specify a subset of keys to extract values from
 */
type ValueOf<ObjectType, ValueType extends keyof ObjectType = keyof ObjectType> = ObjectType[ValueType];

export default ValueOf;
