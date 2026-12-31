export interface ProjectFormValues {
  name: string
  description: string
  tags: string[]
  source_url: string
  license: string
}

export const EMPTY_PROJECT_FORM: ProjectFormValues = {
  name: "",
  description: "",
  tags: [],
  source_url: "",
  license: "",
}
