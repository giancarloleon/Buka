/**
 * Textos que cambian según el tipo de negocio. El motor es el mismo: en una
 * barbería los recursos son empleados y se reservan servicios; en unas canchas,
 * los recursos son canchas y se reservan modalidades (Fútbol 5 · 60 min).
 */

export type BusinessType = 'barbershop' | 'hair_salon' | 'sports_court'

export const businessTypeLabels: Record<BusinessType, string> = {
  barbershop: 'Barbería',
  hair_salon: 'Peluquería',
  sports_court: 'Canchas deportivas',
}

export type Vocabulary = {
  /** Los recursos son canchas: sin cuentas vinculadas ni «su agenda». */
  courts: boolean
  Resource: string
  Resources: string
  resources: string
  newResource: string
  editResource: string
  resourceAdded: string
  resourceUpdated: string
  resourceDeleted: string
  noResources: string
  addResource: string
  allResources: string
  anyResource: string
  resourcesIntro: string
  resourceServices: string
  countResources: (n: number) => string
  /** Paso y pregunta de la página pública. */
  who: string
  whoStep: string
  Service: string
  Services: string
  services: string
  newService: string
  editService: string
  serviceCreated: string
  serviceUpdated: string
  serviceDeleted: string
  noServices: string
  createService: string
  firstService: string
  chooseService: string
  whatQuestion: string
  topServices: string
  byResource: string
  occupancyByResource: string
  /** «Corte con Luis» / «Fútbol 5 en Cancha 1». */
  joiner: string
  /** Nombre del rol `employee`: en canchas es recepción. */
  employeeRole: string
  inactive: string
  noResourcesHint: string
  noServicesAssigned: string
  resourceDialogHint: string
  firstServiceNeeded: string
  resourceNotFound: string
  /** Recurso que realiza / admite cada servicio, en la ficha del servicio. */
  serviceResources: string
}

const salon: Vocabulary = {
  courts: false,
  Resource: 'Empleado',
  Resources: 'Empleados',
  resources: 'empleados',
  newResource: 'Nuevo empleado',
  editResource: 'Editar empleado',
  resourceAdded: 'Empleado añadido',
  resourceUpdated: 'Empleado actualizado',
  resourceDeleted: 'Empleado eliminado',
  noResources: 'Aún no hay empleados',
  addResource: 'Añadir empleado',
  allResources: 'Todos los empleados',
  anyResource: 'Cualquiera disponible',
  resourcesIntro: 'Quién atiende y qué servicios realiza cada uno.',
  resourceServices: 'Servicios que realiza',
  countResources: (n) => (n === 1 ? '1 empleado' : `${n} empleados`),
  who: '¿Con quién?',
  whoStep: 'Profesional',
  Service: 'Servicio',
  Services: 'Servicios',
  services: 'servicios',
  newService: 'Nuevo servicio',
  editService: 'Editar servicio',
  serviceCreated: 'Servicio creado',
  serviceUpdated: 'Servicio actualizado',
  serviceDeleted: 'Servicio eliminado',
  noServices: 'Aún no tienes servicios',
  createService: 'Crear servicio',
  firstService: 'Crea tu primer servicio para que tus clientes puedan reservarlo.',
  chooseService: 'Elige un servicio',
  whatQuestion: '¿Qué servicio quieres?',
  topServices: 'Servicios más reservados',
  byResource: 'Reservas por empleado',
  occupancyByResource: 'Ocupación por empleado',
  joiner: 'con',
  employeeRole: 'Empleado',
  inactive: 'Inactivo',
  noResourcesHint:
    'Añade a las personas de tu equipo para que tus clientes puedan elegir con quién reservar.',
  noServicesAssigned: 'Sin servicios asignados',
  resourceDialogHint: 'Los clientes podrán elegirle al reservar los servicios que realiza.',
  firstServiceNeeded: 'Primero crea algún servicio.',
  resourceNotFound: 'No se encontró el empleado.',
  serviceResources: 'Empleados que lo realizan',
}

const courts: Vocabulary = {
  courts: true,
  Resource: 'Cancha',
  Resources: 'Canchas',
  resources: 'canchas',
  newResource: 'Nueva cancha',
  editResource: 'Editar cancha',
  resourceAdded: 'Cancha añadida',
  resourceUpdated: 'Cancha actualizada',
  resourceDeleted: 'Cancha eliminada',
  noResources: 'Aún no hay canchas',
  addResource: 'Añadir cancha',
  allResources: 'Todas las canchas',
  anyResource: 'Cualquier cancha libre',
  resourcesIntro: 'Tus canchas y qué modalidades se juegan en cada una.',
  resourceServices: 'Modalidades que admite',
  countResources: (n) => (n === 1 ? '1 cancha' : `${n} canchas`),
  who: '¿Qué cancha?',
  whoStep: 'Cancha',
  Service: 'Modalidad',
  Services: 'Modalidades',
  services: 'modalidades',
  newService: 'Nueva modalidad',
  editService: 'Editar modalidad',
  serviceCreated: 'Modalidad creada',
  serviceUpdated: 'Modalidad actualizada',
  serviceDeleted: 'Modalidad eliminada',
  noServices: 'Aún no tienes modalidades',
  createService: 'Crear modalidad',
  firstService: 'Crea tu primera modalidad (p. ej. Fútbol 5 · 60 min) para que tus clientes puedan reservar.',
  chooseService: 'Elige una modalidad',
  whatQuestion: '¿Qué quieres reservar?',
  topServices: 'Modalidades más reservadas',
  byResource: 'Reservas por cancha',
  occupancyByResource: 'Ocupación por cancha',
  joiner: 'en',
  employeeRole: 'Recepción',
  inactive: 'Inactiva',
  noResourcesHint: 'Añade tus canchas para que tus clientes puedan reservarlas.',
  noServicesAssigned: 'Sin modalidades asignadas',
  resourceDialogHint: 'Los clientes podrán reservarla en las modalidades que admite.',
  firstServiceNeeded: 'Primero crea alguna modalidad.',
  resourceNotFound: 'No se encontró la cancha.',
  serviceResources: 'Canchas donde se juega',
}

export function vocabularyFor(type: BusinessType | undefined): Vocabulary {
  return type === 'sports_court' ? courts : salon
}
